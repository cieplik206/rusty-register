//! Port of `packages/Webkul/Admin/tests/Feature/Settings/DataTransferTest.php`.

use app::models::data_transfer::Import;
use app::support::translator::trans;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{admin_session, assert_see_text, form_fields, login_as_admin, merge, route, route_with};

/// `beforeEach`: `Storage::fake('private')`.
fn fake_private_disk() -> laravel::Result<FakeDisk> {
    storage::fake("private")
}

/// `createImport($attributes)`: an import record with sensible defaults.
async fn create_import(attributes: Value) -> laravel::Result<Import> {
    let attributes = merge(
        json!({
            "type": "products",
            "state": "pending",
            "file_path": "imports/test.csv",
            "action": "append",
            "validation_strategy": "stop-on-errors",
            "allowed_errors": 10,
            "field_separator": ",",
            "processed_rows_count": 0,
        }),
        attributes,
    );
    let text = |key: &str| attributes[key].as_str().unwrap_or_default().to_owned();
    let number = |key: &str| attributes[key].as_i64().unwrap_or_default() as i32;

    create!(Import {
        r#type: text("type"),
        state: text("state"),
        file_path: text("file_path"),
        action: text("action"),
        validation_strategy: text("validation_strategy"),
        allowed_errors: number("allowed_errors"),
        field_separator: text("field_separator"),
        processed_rows_count: number("processed_rows_count"),
    })
    .await
}

/// `UploadedFile::fake()->createWithContent($name, $content)`.
fn file_with_content(name: &str, content: &str) -> Attachment {
    Attachment::from_data(content.as_bytes().to_vec(), name)
}

/// `postJson`/`putJson` of an import form whose `file` is an upload: the file goes alongside the
/// JSON fields.
fn import_form(fields: Value) -> Vec<(String, String)> {
    form_fields(fields)
}

// Index

#[laravel::test]
async fn should_return_the_data_transfer_imports_index_page(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.data_transfer.imports.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.data-transfer.imports.index.title", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_data_transfer_imports_index_page(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    app.get(route("admin.settings.data_transfer.imports.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_data_transfer_import_create_page(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.data_transfer.imports.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.data-transfer.imports.create.title", &[]),
    );
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_an_import_with_a_csv_file(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let file = file_with_content("customers.csv", "email,first_name,last_name\njohn@example.com,John,Doe");

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.data_transfer.imports.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("file", file)
        .form(import_form(json!({
            "type": "customers",
            "action": "append",
            "validation_strategy": "stop-on-errors",
            "allowed_errors": 10,
            "field_separator": ",",
        })))
        .await
        .assert_redirect()
        .assert_session_present("success");

    app.assert_database_has(
        "imports",
        json!({ "type": "customers", "action": "append", "state": "pending" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_store_an_import_with_an_xml_file(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let file = file_with_content(
        "customers.xml",
        r#"<?xml version="1.0"?><customers><customer email="test@example.com"/></customers>"#,
    );

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.data_transfer.imports.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("file", file)
        .form(import_form(json!({
            "type": "customers",
            "action": "delete",
            "validation_strategy": "skip-errors",
            "allowed_errors": 5,
            "field_separator": ",",
        })))
        .await
        .assert_redirect()
        .assert_session_present("success");

    app.assert_database_has("imports", json!({ "type": "customers", "action": "delete" }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_accept_all_supported_file_formats(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let admin = login_as_admin().await?;

    let formats = [
        ("csv", "text/csv"),
        ("xml", "text/xml"),
        ("xls", "application/vnd.ms-excel"),
        (
            "xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
    ];

    for (extension, mime_type) in formats {
        app.post(route("admin.settings.data_transfer.imports.store"))
            .with_session(admin_session(&admin))
            .header("accept", "application/json")
            .attach(
                "file",
                Attachment::fake(format!("test.{extension}"), 100).mime(mime_type),
            )
            .form(import_form(json!({
                "type": "products",
                "action": "append",
                "validation_strategy": "stop-on-errors",
                "allowed_errors": 10,
                "field_separator": ",",
            })))
            .await
            .assert_redirect();
    }
    Ok(())
}

#[laravel::test]
async fn should_accept_a_csv_file_with_text_plain_mime_type(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let file = file_with_content("test.csv", "id,name\n1,Test");

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.data_transfer.imports.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("file", file)
        .form(import_form(json!({
            "type": "products",
            "action": "append",
            "validation_strategy": "stop-on-errors",
            "allowed_errors": 0,
            "field_separator": ",",
        })))
        .await
        .assert_redirect()
        .assert_session_present("success");
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.data_transfer.imports.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["type"])
        .assert_invalid(&["action"])
        .assert_invalid(&["validation_strategy"])
        .assert_invalid(&["allowed_errors"])
        .assert_invalid(&["field_separator"])
        .assert_invalid(&["file"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_with_an_invalid_file_type_on_store(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.data_transfer.imports.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("file", Attachment::fake("invalid.txt", 100).mime("text/plain"))
        .form(import_form(json!({
            "type": "products",
            "action": "append",
            "validation_strategy": "stop-on-errors",
            "allowed_errors": 10,
            "field_separator": ",",
        })))
        .await
        .assert_unprocessable()
        .assert_invalid(&["file"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_with_an_invalid_action_on_store(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let file = file_with_content("test.csv", "data");

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.data_transfer.imports.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("file", file)
        .form(import_form(json!({
            "type": "products",
            "action": "invalid_action",
            "validation_strategy": "stop-on-errors",
            "allowed_errors": 10,
            "field_separator": ",",
        })))
        .await
        .assert_unprocessable()
        .assert_invalid(&["action"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_with_an_invalid_validation_strategy_on_store(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let file = file_with_content("test.csv", "data");

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.data_transfer.imports.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("file", file)
        .form(import_form(json!({
            "type": "products",
            "action": "append",
            "validation_strategy": "invalid_strategy",
            "allowed_errors": 10,
            "field_separator": ",",
        })))
        .await
        .assert_unprocessable()
        .assert_invalid(&["validation_strategy"]);
    Ok(())
}

#[laravel::test]
async fn should_handle_the_process_in_queue_option_on_store(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.data_transfer.imports.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("file", file_with_content("queue.csv", "data"))
        .form(import_form(json!({
            "type": "customers",
            "action": "append",
            "validation_strategy": "stop-on-errors",
            "allowed_errors": 10,
            "field_separator": ",",
            "process_in_queue": 1,
        })))
        .await
        .assert_redirect()
        .assert_session_present("success");

    let queued = Import::query()
        .filter(Import::process_in_queue.eq(true))
        .order_by(Import::created_at.desc())
        .first()
        .await?;

    let queued = queued.expect("an import was stored to be processed in the queue");
    assert!(queued.process_in_queue);

    app.post(route("admin.settings.data_transfer.imports.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("file", file_with_content("no_queue.csv", "data"))
        .form(import_form(json!({
            "type": "products",
            "action": "delete",
            "validation_strategy": "skip-errors",
            "allowed_errors": 5,
            "field_separator": ";",
        })))
        .await
        .assert_redirect();

    let not_queued = Import::query()
        .filter(Import::r#type.eq("products"))
        .filter(Import::field_separator.eq(";"))
        .order_by(Import::created_at.desc())
        .first()
        .await?;

    assert!(!not_queued.expect("the second import was stored").process_in_queue);
    Ok(())
}

#[laravel::test]
async fn should_sanitize_the_filename_on_store(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.data_transfer.imports.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("file", file_with_content("../../malicious.csv", "data"))
        .form(import_form(json!({
            "type": "products",
            "action": "append",
            "validation_strategy": "stop-on-errors",
            "allowed_errors": 10,
            "field_separator": ",",
        })))
        .await
        .assert_redirect();

    let import = Import::query()
        .order_by(Import::created_at.desc())
        .first()
        .await?
        .expect("the import was stored");

    assert!(import.file_path.contains("imports/"));
    assert!(!import.file_path.contains("../"));
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_edit_page_for_an_existing_import(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let import = create_import(json!({})).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with(
            "admin.settings.data_transfer.imports.edit",
            vec![import.id.into()],
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.data-transfer.imports.edit.title", &[]),
    );
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_import_with_a_new_file(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let import = create_import(json!({ "file_path": "imports/old.csv" })).await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.settings.data_transfer.imports.update",
        vec![import.id.into()],
    ))
    .with_session(admin_session(&admin))
    .header("accept", "application/json")
    .attach("file", file_with_content("products.csv", "sku,name\nSKU-001,Product 1"))
    .form(import_form(json!({
        "type": "products",
        "action": "append",
        "validation_strategy": "stop-on-errors",
        "allowed_errors": 15,
        "field_separator": ",",
    })))
    .await
    .assert_redirect()
    .assert_session_present("success");

    let import = Import::find_or_fail(import.id).await?;

    assert_eq!(import.allowed_errors, 15);
    assert_eq!(import.state, "pending");
    Ok(())
}

#[laravel::test]
async fn should_update_an_existing_import_without_providing_a_new_file(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let import = create_import(json!({ "type": "customers", "file_path": "imports/existing.csv" })).await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.settings.data_transfer.imports.update",
        vec![import.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "type": "customers",
        "action": "append",
        "validation_strategy": "stop-on-errors",
        "allowed_errors": 20,
        "field_separator": ",",
    }))
    .await
    .assert_redirect()
    .assert_session_present("success");

    let import = Import::find_or_fail(import.id).await?;

    assert_eq!(import.allowed_errors, 20);
    assert_eq!(import.file_path, "imports/existing.csv");
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_an_import_and_its_file(app: Application) -> laravel::Result<()> {
    let disk = fake_private_disk()?;

    let import = create_import(json!({})).await?;

    disk.put(&import.file_path, "test content").await?;

    let admin = login_as_admin().await?;

    app.delete(route_with(
        "admin.settings.data_transfer.imports.delete",
        vec![import.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_ok()
    .assert_json_fragment(json!({
        "message": trans("admin::app.settings.data-transfer.imports.delete-success", &[]),
    }));

    app.assert_database_missing("imports", json!({ "id": import.id })).await;
    Ok(())
}

// Import

#[laravel::test]
async fn should_return_the_import_page_with_stats(app: Application) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let import = create_import(json!({ "type": "customers", "processed_rows_count": 0 })).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with(
            "admin.settings.data_transfer.imports.import",
            vec![import.id.into()],
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &import.r#type);
    Ok(())
}

// Validate

#[laravel::test]
async fn should_validate_an_xls_import_whose_sheet_reports_columns_past_the_header(
    app: Application,
) -> laravel::Result<()> {
    let disk = fake_private_disk()?;

    let import = create_import(json!({ "type": "customers", "file_path": "imports/customers.xls" })).await?;

    // The PHP test reads `packages/Webkul/Admin/tests/e2e-pw/data/data-transfer/customers.xls`,
    // which the port keeps with the end-to-end suite.
    let contents = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/e2e/admin/data/data-transfer/customers.xls"
    ))?;

    disk.put(&import.file_path, contents).await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.settings.data_transfer.imports.validate",
        vec![import.id.into()],
    ))
    .with_session(admin_session(&admin))
    .header("accept", "application/json")
    .await
    .assert_ok()
    .assert_json_path("is_valid", true);
    Ok(())
}

// Not a port: the spreadsheets the browser suite imports, whose type shows past the first 8 KB
// the framework sniffs: an Excel 97 workbook's compound file directory, an Office Open XML zip's
// workbook entry.

#[laravel::test]
async fn should_accept_the_real_spreadsheets_whose_type_shows_past_their_first_kilobytes(
    app: Application,
) -> laravel::Result<()> {
    let _disk = fake_private_disk()?;

    let admin = login_as_admin().await?;

    let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/e2e/admin/data/data-transfer");

    for (r#type, file) in [
        ("products", "products.xls"),
        ("products", "products.xlsx"),
        ("tax_rates", "tax-rates.xlsx"),
    ] {
        let response = app
            .post(route("admin.settings.data_transfer.imports.store"))
            .with_session(admin_session(&admin))
            .attach("file", Attachment::from_path(format!("{fixtures}/{file}")))
            .form(import_form(json!({
                "type": r#type,
                "action": "append",
                "validation_strategy": "stop-on-errors",
                "allowed_errors": 10,
                "field_separator": ",",
            })))
            .await;

        response.assert_redirect();

        let location = response.header("location").unwrap_or_default().to_owned();
        assert!(
            location.contains("/imports/import/"),
            "{file} was refused: redirected to {location}"
        );
    }
    Ok(())
}

// Not a port: the tax rates the browser suite imports from an Office Open XML workbook, which
// keeps `is_zip_range` as the number 0.

#[laravel::test]
async fn should_validate_an_xlsx_tax_rate_import_whose_flags_are_stored_as_numbers(
    app: Application,
) -> laravel::Result<()> {
    let disk = fake_private_disk()?;

    let import = create_import(json!({ "type": "tax_rates", "file_path": "imports/tax-rates.xlsx" })).await?;

    let contents = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/e2e/admin/data/data-transfer/tax-rates.xlsx"
    ))?;

    disk.put(&import.file_path, contents).await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.settings.data_transfer.imports.validate",
        vec![import.id.into()],
    ))
    .with_session(admin_session(&admin))
    .header("accept", "application/json")
    .await
    .assert_ok()
    .assert_json_path("is_valid", true);
    Ok(())
}
