//! Port of `Webkul\Admin\Http\Controllers\Settings\DataTransfer\ImportController`.

use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::storage::{self, Disk};
use laravel::stream::TryStreamExt;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::{Map, Value, json};

use super::{datagrid, message, request_only};
use crate::admin::data_grids::settings::imports::ImportDataGrid;
use crate::data_transfer::import::{self, IMAGE_SOURCE_DIRECTORY, IMAGE_SOURCE_UPLOAD, ImportHelper};
use crate::data_transfer::import_repository;
use crate::http::validation::MimeTypes;
use crate::models::data_transfer::{Import, ImportBatch};
use crate::support::php::basename;
use crate::support::translator::trans;
use crate::support::{core, routes};

/// `$supportedFormats`.
const SUPPORTED_FORMATS: [&str; 4] = ["csv", "xls", "xlsx", "xml"];

/// The `mimetypes` an import's source file may be of.
const SOURCE_MIME_TYPES: &[&str] = &[
    "text/csv",
    "text/plain",
    "application/csv",
    "application/vnd.ms-excel",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "text/xml",
    "application/xml",
];

/// `MAX_IMAGES_ARCHIVE_SIZE`: the largest images archive accepted, in KB (100 MB).
const MAX_IMAGES_ARCHIVE_SIZE: usize = 102_400;

/// `MAX_IMAGES_ARCHIVE_ENTRIES`: the most entries an images archive may have.
const MAX_IMAGES_ARCHIVE_ENTRIES: usize = 5000;

/// `IMAGE_ARCHIVE_EXTENSIONS`: the files of an images archive that are unpacked.
const IMAGE_ARCHIVE_EXTENSIONS: [&str; 6] = ["bmp", "gif", "jpeg", "jpg", "png", "webp"];

/// `MAX_IMAGES_ARCHIVE_UNPACKED_SIZE`: the most an images archive may unpack to (1 GB).
const MAX_IMAGES_ARCHIVE_UNPACKED_SIZE: u64 = 1_073_741_824;

/// The disk every file an import owns is kept on.
const DISK: &str = "private";

/// The import form, as `store` and `update` validate it.
#[laravel::input]
pub struct ImportForm {
    #[validate(required)]
    r#type: Option<String>,
    #[validate(required, one_of(["append", "delete"]))]
    action: Option<String>,
    #[validate(required, one_of(["stop-on-errors", "skip-errors"]))]
    validation_strategy: Option<String>,
    #[validate(required, min_value(0))]
    allowed_errors: Option<i64>,
    #[validate(required, max_length(255))]
    field_separator: Option<String>,
    file: Option<UploadedFile>,
    image_source: Option<String>,
    upload_images: Option<UploadedFile>,
    images_directory_path: Option<String>,
}

impl ValidatesRequest for ImportForm {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    /// The importer types, the source file (required unless an import is being updated), and
    /// `imageRules($type, $importId)`.
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let import_id = request
            .current_route()
            .and_then(|route| route.param("id"))
            .and_then(|id| id.parse::<u32>().ok());

        let mut file_rules = vec![
            Rule::extensions(SUPPORTED_FORMATS),
            Rule::custom(MimeTypes(SOURCE_MIME_TYPES)),
        ];

        if import_id.is_none() {
            file_rules.insert(0, Rule::required());
        }

        let mut rules = rules
            .field("type", [Rule::one_of(import::importers().keys().cloned())])
            .field("file", file_rules);

        if import::type_supports_images(self.r#type.as_deref()) {
            let archive_uploaded = match import_id {
                Some(id) => count_uploaded_images(id).await? > 0,
                None => false,
            };

            let mut archive_rules = vec![Rule::mimes(["zip"]), Rule::max_kilobytes(MAX_IMAGES_ARCHIVE_SIZE)];

            if !archive_uploaded {
                archive_rules.insert(0, Rule::required_if("image_source", IMAGE_SOURCE_UPLOAD));
            }

            rules = rules
                .field("image_source", [Rule::one_of(["url", "upload", "directory"])])
                .field("upload_images", archive_rules)
                .field(
                    "images_directory_path",
                    [Rule::required_if("image_source", IMAGE_SOURCE_DIRECTORY)],
                );
        }

        Ok(rules)
    }
}

/// The fields `request()->only([...])` saves of the form.
const FIELDS: [&str; 6] = [
    "type",
    "action",
    "process_in_queue",
    "validation_strategy",
    "allowed_errors",
    "field_separator",
];

/// `admin.settings.data_transfer.imports.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(ImportDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.settings.data-transfer.imports.index", ()).into_response())
}

/// `admin.settings.data_transfer.imports.create`.
pub async fn create() -> laravel::Result<Response> {
    Ok(crate::admin_ui::page(
        "admin.settings.data-transfer.imports.create",
        form_data(json!({ "supportedFormats": SUPPORTED_FORMATS })),
    )
    .into_response())
}

/// `admin.settings.data_transfer.imports.store`: the record is created first, so the files it
/// owns live under its own `imports/{id}` folder; it is removed again if they cannot be stored.
pub async fn store(session: Session, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<ImportForm>().await?;

    let mut data = saved_fields(form.r#type.as_deref());
    data.insert("file_path".to_owned(), json!(""));

    let import = import_repository::create(&Value::Object(data.clone())).await?;

    let stored = match store_import_files(&form, import.id).await {
        Ok(files) => import_repository::update(&Value::Object(files), import.id).await,
        Err(error) => Err(error),
    };

    let import = match stored {
        Ok(import) => import,
        Err(error) => {
            purge_import_files(import.id).await?;

            import_repository::delete(import.id).await?;

            return Err(error);
        }
    };

    session.flash(
        "success",
        trans("admin::app.settings.data-transfer.imports.create-success", &[]),
    );

    Ok(Redirect::to(routes::url(
        "admin.settings.data_transfer.imports.import",
        vec![import.id.into()],
    )?))
}

/// `admin.settings.data_transfer.imports.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    Ok(crate::admin_ui::page(
        "admin.settings.data-transfer.imports.edit",
        form_data(json!({
            "import": import,
            "supportedFormats": SUPPORTED_FORMATS,
            "uploadedImagesCount": count_uploaded_images(id).await?,
        })),
    )
    .into_response())
}

/// `admin.settings.data_transfer.imports.update`: editing resets the import to pending and drops
/// what was generated from the file it had.
pub async fn update(session: Session, Params(id): Params<u32>, request: Request) -> laravel::Result<Redirect> {
    let import = Import::find_or_fail(id).await?;

    let form = request.validate::<ImportForm>().await?;

    let mut data = saved_fields(form.r#type.as_deref());

    for (key, value) in [
        ("state", json!(import::STATE_PENDING)),
        ("processed_rows_count", json!(0)),
        ("invalid_rows_count", json!(0)),
        ("errors_count", json!(0)),
        ("errors", Value::Null),
        ("error_file_path", Value::Null),
        ("started_at", Value::Null),
        ("completed_at", Value::Null),
        ("summary", Value::Null),
    ] {
        data.insert(key.to_owned(), value);
    }

    purge_processed_files(import.id).await?;

    if form.file.is_some() {
        private_disk()?.delete(&import.file_path).await?;
    }

    data.extend(store_import_files(&form, import.id).await?);

    let import = import_repository::update(&Value::Object(data), import.id).await?;

    session.flash(
        "success",
        trans("admin::app.settings.data-transfer.imports.update-success", &[]),
    );

    Ok(Redirect::to(routes::url(
        "admin.settings.data_transfer.imports.import",
        vec![import.id.into()],
    )?))
}

/// `admin.settings.data_transfer.imports.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    let deleted = async {
        purge_import_files(import.id).await?;

        import_repository::delete(id).await
    };

    match deleted.await {
        Ok(()) => Ok(message("admin::app.settings.data-transfer.imports.delete-success").into_response()),
        Err(_) => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            message("admin::app.settings.data-transfer.imports.delete-failed"),
        )
            .into_response()),
    }
}

/// `admin.settings.data_transfer.imports.import`: the import screen, with the steps this import
/// walks through.
pub async fn show_import(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    let state = if import.state == import::STATE_LINKING && import::is_indexing_required(&import) {
        import::STATE_INDEXING
    } else {
        import::STATE_COMPLETED
    };

    let stats = import::stats(&import, state).await?;

    Ok(crate::admin_ui::page(
        "admin.settings.data-transfer.imports.import",
        json!({
            "isValid": import::is_valid(&import),
            "stats": stats,
            "hasImagePhase": import::has_image_phase(&import),
            "hasLinkPhase": import::is_linking_required(&import),
            "hasIndexPhase": import::is_indexing_required(&import),
            "import": import,
        }),
    )
    .into_response())
}

/// `admin.settings.data_transfer.imports.validate`: the whole file validated at once.
pub async fn validate_import(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    attempt(async {
        let mut helper = ImportHelper::new(import);
        let is_valid = helper.validate().await?;

        Ok(json!({ "is_valid": is_valid, "import": helper.import() }))
    })
    .await
}

/// `admin.settings.data_transfer.imports.validate_chunk`: the next chunk of the file validated.
pub async fn validate_chunk(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    attempt(async { ImportHelper::new(import).validate_chunk(None).await }).await
}

/// `admin.settings.data_transfer.imports.validate_queued`: the file's validation handed to the
/// queue.
pub async fn validate_queued(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    attempt(async { Ok(json!({ "total": ImportHelper::new(import).queue_validation().await? })) }).await
}

/// `admin.settings.data_transfer.imports.validate_status`: how far the queued validation is.
pub async fn validate_status(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    attempt(async {
        let mut helper = ImportHelper::new(import);
        let mut progress = helper.queued_validation_progress().await?;

        if progress["done"].as_bool() == Some(true) {
            progress["is_valid"] = json!(helper.is_valid());
            progress["import"] = json!(helper.import());
        }

        Ok(progress)
    })
    .await
}

/// `admin.settings.data_transfer.imports.download_images`: the next images fetched.
pub async fn download_images(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    attempt(async { ImportHelper::new(import).download_images().await }).await
}

/// `admin.settings.data_transfer.imports.download_images_queued`: the images' download handed to
/// the queue.
pub async fn download_images_queued(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    attempt(async { Ok(json!({ "total": ImportHelper::new(import).queue_image_download().await? })) }).await
}

/// `admin.settings.data_transfer.imports.download_images_status`.
pub async fn download_images_status(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    attempt(async { ImportHelper::new(import).queued_image_progress().await }).await
}

/// `admin.settings.data_transfer.imports.start`: the next batch imported, or, in the queue, every
/// batch.
pub async fn start(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    if import.processed_rows_count == 0 {
        return Ok(failure("admin::app.settings.data-transfer.imports.nothing-to-import"));
    }

    let mut helper = ImportHelper::new(import.clone());

    if !helper.is_valid() {
        return Ok(failure("admin::app.settings.data-transfer.imports.not-valid"));
    }

    if import.process_in_queue && laravel::config().queue.default == "sync" {
        return Ok(failure("admin::app.settings.data-transfer.imports.setup-queue-error"));
    }

    if import.process_in_queue {
        let started = async {
            if helper.claim_for_processing().await? {
                helper.start(None).await?;
            }

            Ok::<_, laravel::Error>(())
        }
        .await;

        if let Err(error) = started {
            laravel::report(error);

            return Ok(failure("admin::app.settings.data-transfer.imports.processing-failed"));
        }

        return step_response(&helper, import::STATE_PROCESSED).await;
    }

    if import.state == import::STATE_VALIDATED {
        helper.started().await?;
    }

    match first_batch_in_state(import.id, import::STATE_PENDING).await? {
        Some(batch) => {
            if let Err(error) = helper.start(Some(&batch)).await {
                laravel::report(error);

                return Ok(failure("admin::app.settings.data-transfer.imports.processing-failed"));
            }
        }
        None => {
            if helper.is_linking_required() {
                helper.linking().await?;
            } else if helper.is_indexing_required() {
                helper.indexing().await?;
            } else {
                helper.completed().await?;
            }
        }
    }

    step_response(&helper, import::STATE_PROCESSED).await
}

/// `admin.settings.data_transfer.imports.link`: the next batch linked.
pub async fn link(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    if import.processed_rows_count == 0 {
        return Ok(failure("admin::app.settings.data-transfer.imports.nothing-to-import"));
    }

    let mut helper = ImportHelper::new(import.clone());

    if !helper.is_valid() {
        return Ok(failure("admin::app.settings.data-transfer.imports.not-valid"));
    }

    if import.state == import::STATE_PROCESSED {
        helper.linking().await?;
    }

    match first_batch_in_state(import.id, import::STATE_PROCESSED).await? {
        Some(batch) => {
            if let Err(error) = helper.link(&batch).await {
                laravel::report(error);

                return Ok(failure("admin::app.settings.data-transfer.imports.processing-failed"));
            }
        }
        None => {
            if helper.is_indexing_required() {
                helper.indexing().await?;
            } else {
                helper.completed().await?;
            }
        }
    }

    step_response(&helper, import::STATE_LINKED).await
}

/// `admin.settings.data_transfer.imports.index_data`: the next batch indexed.
pub async fn index_data(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    if import.processed_rows_count == 0 {
        return Ok(failure("admin::app.settings.data-transfer.imports.nothing-to-import"));
    }

    let mut helper = ImportHelper::new(import.clone());

    if !helper.is_valid() {
        return Ok(failure("admin::app.settings.data-transfer.imports.not-valid"));
    }

    if import.state == import::STATE_LINKED {
        helper.indexing().await?;
    }

    match first_batch_in_state(import.id, import::STATE_LINKED).await? {
        Some(batch) => {
            if let Err(error) = helper.index(&batch).await {
                laravel::report(error);

                return Ok(failure("admin::app.settings.data-transfer.imports.processing-failed"));
            }
        }
        None => helper.completed().await?,
    }

    step_response(&helper, import::STATE_INDEXED).await
}

/// `$import->batches->where('state', $state)->first()`.
async fn first_batch_in_state(import_id: u32, state: &str) -> laravel::Result<Option<ImportBatch>> {
    Ok(ImportBatch::query()
        .filter(ImportBatch::import_id.eq(import_id))
        .get()
        .await?
        .into_iter()
        .find(|batch| batch.state == state))
}

/// The response of a step: the batches' stats in the state the step moves them to, and the import.
async fn step_response(helper: &ImportHelper, state: &str) -> laravel::Result<Response> {
    Ok(Json(json!({
        "stats": helper.stats(state).await?,
        "import": helper.import(),
    }))
    .into_response())
}

/// A step that cannot run: `400` with its message.
fn failure(key: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "message": trans(key, &[]) }))).into_response()
}

/// `attempt($step)`: the step's JSON, or a reported failure as `processing-failed`.
async fn attempt(step: impl Future<Output = laravel::Result<Value>>) -> laravel::Result<Response> {
    match step.await {
        Ok(body) => Ok(Json(body).into_response()),
        Err(error) => {
            laravel::report(error);

            Ok(failure("admin::app.settings.data-transfer.imports.processing-failed"))
        }
    }
}

/// `admin.settings.data_transfer.imports.stats`, for the processed batches.
pub async fn stats(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    import_stats(id, import::STATE_PROCESSED).await
}

/// `admin.settings.data_transfer.imports.stats` with a state.
pub async fn stats_in_state(Params((id, state)): Params<(u32, String)>) -> laravel::Result<Json<Value>> {
    import_stats(id, &state).await
}

async fn import_stats(id: u32, state: &str) -> laravel::Result<Json<Value>> {
    let import = Import::find_or_fail(id).await?;

    Ok(Json(json!({
        "stats": import::stats(&import, state).await?,
        "import": import,
    })))
}

/// `admin.settings.data_transfer.imports.download`: the import's source file.
pub async fn download(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    Ok(private_disk()?.download(&import.file_path)?.into_response())
}

/// `admin.settings.data_transfer.imports.download_error_report`.
pub async fn download_error_report(Params(id): Params<u32>) -> laravel::Result<Response> {
    let import = Import::find_or_fail(id).await?;

    let Some(path) = import.error_file_path.filter(|path| !path.is_empty()) else {
        return Err(laravel::abort(404));
    };

    Ok(private_disk()?.download(&path)?.into_response())
}

/// `admin.settings.data_transfer.imports.download_sample`.
pub async fn download_sample(Params((import_type, format)): Params<(String, String)>) -> laravel::Result<Response> {
    let sample = import::importers()
        .get(&import_type)
        .and_then(|importer| importer["sample_paths"].get(&format))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_default();

    Ok(storage::download(&sample)?.into_response())
}

/// `admin.settings.data_transfer.imports.download_sample_zip` without a type: the products'.
pub async fn download_products_sample_zip() -> laravel::Result<Response> {
    sample_images_zip("products").await
}

/// `admin.settings.data_transfer.imports.download_sample_zip`.
pub async fn download_sample_zip(Params(import_type): Params<String>) -> laravel::Result<Response> {
    sample_images_zip(&import_type).await
}

/// `downloadSampleImagesZip($type)`: only an importer that carries images has an archive to hand
/// back.
async fn sample_images_zip(import_type: &str) -> laravel::Result<Response> {
    let sample = import::importers()
        .get(import_type)
        .and_then(|importer| importer.get("sample_images_zip_path"))
        .and_then(Value::as_str)
        .filter(|path| !path.is_empty())
        .map(str::to_owned);

    match sample {
        Some(path) if storage::exists(&path).await? => Ok(storage::download(&path)?.into_response()),
        _ => Err(laravel::abort(404)),
    }
}

/// The view data the create and edit forms share: the images panel's import types and whether
/// a sample images archive exists.
fn form_data(mut data: Value) -> Value {
    let importers = import::importers();

    let image_types: Vec<&String> = importers
        .keys()
        .filter(|import_type| import::type_supports_images(Some(import_type)))
        .collect();

    let has_sample_images_zip = importers.values().any(|importer| {
        importer
            .get("sample_images_zip_path")
            .is_some_and(crate::support::core::config::is_truthy)
    });

    if let Value::Object(fields) = &mut data {
        fields.insert("imageTypes".to_owned(), json!(image_types));
        fields.insert("hasSampleImagesZip".to_owned(), json!(has_sample_images_zip));
    }

    data
}

/// The form's saved fields, with `process_in_queue` as `request()->boolean()` reads it and the
/// image columns of `imageSourceData($type)`.
fn saved_fields(import_type: Option<&str>) -> Map<String, Value> {
    let Value::Object(mut data) = request_only(&FIELDS) else {
        return Map::new();
    };

    let core = core::current();
    let input = &core.request().input;

    data.insert(
        "process_in_queue".to_owned(),
        json!(input.get("process_in_queue").is_some_and(boolean)),
    );

    if import::type_supports_images(import_type) {
        data.insert(
            "image_source".to_owned(),
            input
                .get("image_source")
                .cloned()
                .unwrap_or_else(|| json!(IMAGE_SOURCE_DIRECTORY)),
        );
        data.insert(
            "images_directory_path".to_owned(),
            input.get("images_directory_path").cloned().unwrap_or(Value::Null),
        );
    }

    data
}

/// `$request->boolean($key)`: `filter_var($value, FILTER_VALIDATE_BOOLEAN)`.
fn boolean(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() == Some(1.0),
        Value::String(text) => matches!(text.trim().to_lowercase().as_str(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}

/// `storeImportFiles($request, $importId)`: the files that came with the import, stored under
/// its own folder, and the columns they set.
async fn store_import_files(form: &ImportForm, import_id: u32) -> laravel::Result<Map<String, Value>> {
    let mut data = Map::new();

    if let Some(file) = &form.file {
        // `storeSourceFile()`: under its original name, so it is recognisable later.
        let path = file
            .store_as(format!("imports/{import_id}"), basename(file.client_name()))
            .disk(DISK)
            .await?;

        data.insert("file_path".to_owned(), json!(path));
    }

    if form.image_source.as_deref() == Some(IMAGE_SOURCE_UPLOAD)
        && let Some(archive) = &form.upload_images
    {
        // A replacement archive starts from an empty directory.
        purge_import_images(import_id).await?;

        store_images_archive(archive, import_id).await?;

        data.insert("images_archive_name".to_owned(), json!(archive.client_name()));
    }

    Ok(data)
}

/// `storeImagesArchive($file, $importId)`: unpacks the images of an uploaded archive into the
/// import's `images` folder.
///
/// PHP stores the archive in that folder to open it and deletes it once unpacked; the port reads
/// the upload in place, which leaves the folder the same.
async fn store_images_archive(archive: &UploadedFile, import_id: u32) -> laravel::Result<String> {
    let directory = format!("imports/{import_id}/images");
    let contents = archive.bytes().await?;

    if let Ok(mut zip) = zip::ZipArchive::new(std::io::Cursor::new(contents))
        && archive_unpacks_within_limits(&mut zip)
    {
        extract_images(&mut zip, &directory).await?;
    }

    Ok(directory)
}

/// `extractImages($zip, $disk, $directory)`: the archive's images, by their paths in it.
async fn extract_images(zip: &mut zip::ZipArchive<std::io::Cursor<Vec<u8>>>, directory: &str) -> laravel::Result<()> {
    let disk = private_disk()?;

    for index in 0..zip.len() {
        let (name, contents) = {
            let Ok(mut entry) = zip.by_index(index) else {
                continue;
            };

            let Ok(name) = entry.name().map(|name| name.into_owned()) else {
                continue;
            };

            if !is_extractable_image(&name) {
                continue;
            }

            let mut contents = Vec::new();

            if std::io::Read::read_to_end(&mut entry, &mut contents).is_err() {
                continue;
            }

            (name, contents)
        };

        disk.put(&format!("{directory}/{name}"), contents).await?;
    }

    Ok(())
}

/// `isExtractableImage($name)`: an image file, with a path that stays inside the folder.
fn is_extractable_image(name: &str) -> bool {
    if name.is_empty() || name.ends_with('/') || name.contains("..") || name.contains('\\') || name.starts_with('/') {
        return false;
    }

    let extension = name
        .rsplit('/')
        .next()
        .and_then(|file| file.rsplit_once('.'))
        .map(|(_, extension)| extension.to_lowercase())
        .unwrap_or_default();

    IMAGE_ARCHIVE_EXTENSIONS.contains(&extension.as_str())
}

/// `archiveUnpacksWithinLimits($zip)`: not too many entries, nor too large once unpacked.
fn archive_unpacks_within_limits(zip: &mut zip::ZipArchive<std::io::Cursor<Vec<u8>>>) -> bool {
    if zip.len() > MAX_IMAGES_ARCHIVE_ENTRIES {
        return false;
    }

    let mut unpacked_size: u64 = 0;

    for index in 0..zip.len() {
        unpacked_size += zip.by_index_raw(index).map(|entry| entry.size()).unwrap_or_default();

        if unpacked_size > MAX_IMAGES_ARCHIVE_UNPACKED_SIZE {
            return false;
        }
    }

    true
}

/// `countUploadedImages($importId)`: how many images the import has unpacked.
async fn count_uploaded_images(import_id: u32) -> laravel::Result<usize> {
    let files: Vec<String> = private_disk()?
        .files(&format!("imports/{import_id}/images"))
        .try_collect()
        .await
        .unwrap_or_default();

    Ok(files.len())
}

/// `purgeImportFiles($importId)`: everything the import owns lives under `imports/{id}`.
async fn purge_import_files(import_id: u32) -> laravel::Result<()> {
    private_disk()?.delete_directory(&format!("imports/{import_id}")).await
}

/// `purgeProcessedFiles($importId)`: what was generated from the source file.
async fn purge_processed_files(import_id: u32) -> laravel::Result<()> {
    private_disk()?
        .delete_directory(&format!("imports/{import_id}/processed"))
        .await
}

/// `purgeImportImages($importId)`.
async fn purge_import_images(import_id: u32) -> laravel::Result<()> {
    private_disk()?
        .delete_directory(&format!("imports/{import_id}/images"))
        .await
}

fn private_disk() -> laravel::Result<Disk> {
    storage::disk(DISK)
}
