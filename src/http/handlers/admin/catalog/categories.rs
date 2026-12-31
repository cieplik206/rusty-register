//! Port of `Webkul\Admin\Http\Controllers\Catalog\CategoryController` and its
//! `CategoryRequest`.

use std::sync::{Arc, Mutex, PoisonError};

use laravel::db::{self, col};
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::{Field, InputValue, Rule, RuleError, Rules, Validate, ValidatesRequest, ValidationRule};
use serde_json::{Map, Value, json};

use super::{MassDestroyRequest, MassUpdateRequest, is_php_boolean_true, request_all, request_boolean};
use crate::admin::data_grids::catalog::categories::CategoryDataGrid;
use crate::admin::validations::ProductCategoryUniqueSlug;
use crate::category;
use crate::events::{
    CategoryCreated, CategoryCreating, CategoryDeleted, CategoryDeleting, CategoryMassUpdated, CategoryMassUpdating,
    CategoryUpdated, CategoryUpdating,
};
use crate::http::handlers::admin::settings::datagrid;
use crate::http::input::Submitted;
use crate::http::validation::Mimes;
use crate::models::category::Category;
use crate::support::core::config::display;
use crate::support::core::rules::Slug;
use crate::support::core::{self, clean_content, media_file_name};
use crate::support::routes;
use crate::support::translator::{self, trans};

/// The logo and banner images a category form uploads, by input name (`logo_path.image_0`),
/// collected as their rules check them.
#[laravel::once]
async fn image_uploads() -> Arc<Mutex<Vec<(String, UploadedFile)>>> {
    Arc::new(Mutex::new(Vec::new()))
}

/// `logo_path.*` and `banner_path.*`: `mimes:bmp,jpeg,jpg,png,webp`.
struct CategoryImage;

impl ValidationRule for CategoryImage {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        Mimes(&["bmp", "jpeg", "jpg", "png", "webp"]).validate(field).await?;

        if let Some(file) = field.value.and_then(InputValue::as_file) {
            image_uploads()
                .await
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((field.name.to_owned(), file.clone()));
        }

        Ok(())
    }
}

/// Laravel's `array`.
struct IsArray;

impl ValidationRule for IsArray {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.map(Submitted::of) {
            None | Some(Submitted::Array(_) | Submitted::Object(_)) => Ok(()),
            _ => Err(field.reject(trans("validation.array", &[]))),
        }
    }
}

/// The rules of each `logo_meta.*` and `banner_meta.*` entry.
#[derive(Validate)]
struct MediaMetaRules {
    #[validate(max_length(255))]
    alt_text: Option<String>,
    #[validate(max_length(150))]
    file_name: Option<String>,
}

/// A map field the form keys by name (`logo_path[image_0]`), or a JSON list.
fn keyed(rules: Rules, name: &str) -> Rules {
    if core::current().request().input.get(name).is_some_and(Value::is_array) {
        rules
    } else {
        rules.keyed(name)
    }
}

/// The rules `CategoryRequest` gives both forms: the images, their meta, the position and the
/// filterable attributes.
fn media_rules(rules: Rules) -> Rules {
    let mut rules = rules;

    for (images, meta) in [("logo_path", "logo_meta"), ("banner_path", "banner_meta")] {
        let label = if images == "logo_path" { "logo" } else { "banner" };

        rules = keyed(
            rules
                .field(images, [Rule::custom(IsArray)])
                .each_value(images, [Rule::custom(CategoryImage)])
                .item_label(
                    images,
                    trans(&format!("admin::app.catalog.categories.create.{label}"), &[]),
                ),
            images,
        );

        rules = keyed(rules.each::<MediaMetaRules>(meta), meta);
    }

    rules
}

/// Laravel's `required_if:other,value1,value2,...`: required when the other field is one of the
/// values.
pub(crate) struct RequiredIfIn {
    pub other: &'static str,
    pub values: &'static [&'static str],
}

impl ValidationRule for RequiredIfIn {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let other = match field.get(self.other).map(Submitted::of) {
            Some(Submitted::String(other)) => other.to_owned(),
            Some(Submitted::Number(other)) => other.to_string(),
            _ => return Ok(()),
        };

        let filled = match field.value.map(Submitted::of) {
            None | Some(Submitted::Null) => false,
            Some(Submitted::String(value)) => !value.trim().is_empty(),
            Some(Submitted::Array(items)) => !items.is_empty(),
            Some(Submitted::Object(entries)) => !entries.is_empty(),
            Some(_) => true,
        };

        if filled || !self.values.contains(&other.as_str()) {
            return Ok(());
        }

        Err(field.reject(trans(
            "validation.required_if",
            &[("other", &field.other_label(self.other)), ("value", &other)],
        )))
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// `description`'s `required_if:display_mode,==,description_only,products_and_description`.
fn description_rule() -> Rule {
    Rule::custom(RequiredIfIn {
        other: "display_mode",
        values: &["==", "description_only", "products_and_description"],
    })
}

/// `CategoryRequest` on `store`.
#[laravel::input]
pub struct StoreCategory {
    #[validate(required, invalid = "The :attribute field must be an integer.")]
    position: Option<i64>,
    #[validate(required, each(required))]
    attributes: Option<Vec<Value>>,
    #[validate(required, max_length(255), Slug)]
    slug: Option<String>,
    #[validate(required)]
    name: Option<Value>,
}

impl ValidatesRequest for StoreCategory {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(media_rules(rules)
            .field(
                "slug",
                [Rule::custom(ProductCategoryUniqueSlug::new(
                    Some("category_translations"),
                    None,
                ))],
            )
            .field("description", [description_rule()])
            .label("name", trans("admin::app.catalog.categories.create.name", &[]))
            .label("slug", trans("admin::app.catalog.categories.create.slug", &[]))
            .label(
                "description",
                trans("admin::app.catalog.categories.create.description", &[]),
            ))
    }
}

/// `CategoryRequest` on `update`: the name, slug and description are the requested locale's.
#[laravel::input]
pub struct UpdateCategory {
    #[validate(required, invalid = "The :attribute field must be an integer.")]
    position: Option<i64>,
    #[validate(required, each(required))]
    attributes: Option<Vec<Value>>,
}

impl ValidatesRequest for UpdateCategory {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let id = request
            .current_route()
            .and_then(|route| route.param("id"))
            .and_then(|id| id.parse::<u32>().ok());

        let locale = core::current().requested_locale_code();
        let (name, slug, description) = (
            format!("{locale}.name"),
            format!("{locale}.slug"),
            format!("{locale}.description"),
        );

        Ok(media_rules(rules)
            .field(
                slug.as_str(),
                (
                    Rule::required(),
                    Rule::max_length(255),
                    Rule::custom(Slug),
                    Rule::custom(ProductCategoryUniqueSlug::new(Some("category_translations"), id)),
                ),
            )
            .field(name.as_str(), [Rule::required()])
            .field(description.as_str(), [description_rule()])
            .label(name, trans("admin::app.catalog.categories.edit.name", &[]))
            .label(slug, trans("admin::app.catalog.categories.edit.slug", &[]))
            .label(
                description,
                trans("admin::app.catalog.categories.edit.description", &[]),
            ))
    }
}

/// The uploads the form's rules collected.
async fn uploads() -> Vec<(String, UploadedFile)> {
    image_uploads()
        .await
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// `$request->only($keys)`: the keys the input has.
fn only(keys: &[&str]) -> Map<String, Value> {
    let input = request_all();

    keys.iter()
        .filter_map(|key| input.get(*key).map(|value| ((*key).to_owned(), value.clone())))
        .collect()
}

/// `AttributeRepository::findWhere(['is_filterable' => 1])`, each named in the current locale.
async fn filterable_attributes() -> laravel::Result<Value> {
    let attributes: Vec<(u32, String, String)> = db::table("attributes")
        .filter(col("is_filterable").eq(true))
        .select(["id", "code", "admin_name"])
        .order_by("id")
        .get()
        .await?;

    let mut list = Vec::new();

    for (id, code, admin_name) in attributes {
        let name: Option<Option<String>> = db::table("attribute_translations")
            .filter(col("attribute_id").eq(id))
            .filter(col("locale").eq(translator::locale()))
            .value("name")
            .await?;

        list.push(json!({
            "id": id,
            "code": code,
            "admin_name": admin_name,
            "name": name.flatten(),
        }));
    }

    Ok(Value::Array(list))
}

/// `admin.catalog.categories.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(CategoryDataGrid::data_grid().await?).await;
    }

    Ok(crate::admin_ui::page("admin.catalog.categories.index", ()).into_response())
}

/// `admin.catalog.categories.create`.
pub async fn create() -> laravel::Result<Response> {
    Ok(crate::admin_ui::page(
        "admin.catalog.categories.create",
        json!({
            "categories": category::category_tree(None).await?,
            "attributes": filterable_attributes().await?,
        }),
    )
    .into_response())
}

/// `admin.catalog.categories.store`.
pub async fn store(session: Session, Valid(_form): Valid<StoreCategory>) -> laravel::Result<Redirect> {
    CategoryCreating {}.dispatch().await?;

    let mut data = only(&[
        "locale",
        "name",
        "parent_id",
        "description",
        "slug",
        "meta_title",
        "meta_keywords",
        "meta_description",
        "position",
        "display_mode",
        "attributes",
        "logo_path",
        "logo_meta",
        "banner_path",
        "banner_meta",
    ]);

    data.insert("status".to_owned(), json!(request_boolean("status")));

    if let Some(description) = data.get("description").filter(|description| is_filled(description)) {
        let cleaned = clean_content(&display(description));
        data.insert("description".to_owned(), json!(cleaned));
    }

    let category = category::create(Value::Object(data), &uploads().await).await?;

    CategoryCreated { category }.dispatch().await?;

    session.flash("success", trans("admin::app.catalog.categories.create-success", &[]));

    routes::redirect("admin.catalog.categories.index")
}

/// PHP's `! empty($value)`.
fn is_filled(value: &Value) -> bool {
    !matches!(value, Value::Null | Value::Bool(false))
        && *value != ""
        && *value != "0"
        && *value != json!(0)
        && !value.as_array().is_some_and(Vec::is_empty)
        && !value.as_object().is_some_and(Map::is_empty)
}

/// `admin.catalog.categories.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    let category = Category::find_or_fail(id).await?;

    let mut data = category::category_json(&category).await?;

    let filterable: Vec<Value> = category
        .filterable_attributes()
        .await?
        .into_iter()
        .map(|attribute| json!({ "id": attribute.id }))
        .collect();
    data["filterableAttributes"] = Value::Array(filterable);
    data["logo_file_name"] = json!(media_file_name::file_name(
        category.logo_path.as_deref().unwrap_or_default()
    ));
    data["banner_file_name"] = json!(media_file_name::file_name(
        category.banner_path.as_deref().unwrap_or_default()
    ));

    Ok(crate::admin_ui::page(
        "admin.catalog.categories.edit",
        json!({
            "category": data,
            "categories": category::category_tree_without_descendant(Some(id)).await?,
            "attributes": filterable_attributes().await?,
        }),
    )
    .into_response())
}

/// `admin.catalog.categories.update`.
pub async fn update(
    session: Session,
    Params(id): Params<u32>,
    Valid(_form): Valid<UpdateCategory>,
) -> laravel::Result<Redirect> {
    CategoryUpdating { id }.dispatch().await?;

    let input = request_all();
    let locale = input.get("locale").map(display);

    let mut data = only(&[
        "locale",
        "parent_id",
        "logo_path",
        "logo_meta",
        "banner_path",
        "banner_meta",
        "position",
        "display_mode",
        "attributes",
    ]);

    data.insert("status".to_owned(), json!(request_boolean("status")));

    if let Some(locale) = locale {
        let mut locale_data = input.get(&locale).cloned().unwrap_or(Value::Null);

        if let Some(description) = locale_data
            .get("description")
            .filter(|description| is_filled(description))
        {
            let cleaned = clean_content(&display(description));
            locale_data["description"] = json!(cleaned);
        }

        data.insert(locale, locale_data);
    }

    let category = category::update(Value::Object(data), id, &uploads().await).await?;

    CategoryUpdated { category }.dispatch().await?;

    session.flash("success", trans("admin::app.catalog.categories.update-success", &[]));

    routes::redirect("admin.catalog.categories.index")
}

/// `isCategoryDeletable`: neither the root category nor a channel's root category is deleted.
async fn is_deletable(category: &Category) -> laravel::Result<bool> {
    if category.id == 1 {
        return Ok(false);
    }

    let roots: Vec<Option<u32>> = db::table("channels").pluck("root_category_id").await?;

    Ok(!roots.contains(&Some(category.id)))
}

/// A JSON message with a status.
fn message(status: StatusCode, key: &str) -> Response {
    (status, Json(json!({ "message": trans(key, &[]) }))).into_response()
}

/// Deletes the category between its events.
async fn delete(id: u32) -> laravel::Result<()> {
    CategoryDeleting { category_id: id }.dispatch().await?;

    category::delete(id).await?;

    CategoryDeleted { id }.dispatch().await
}

/// `admin.catalog.categories.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let category = Category::find_or_fail(id).await?;

    if !is_deletable(&category).await? {
        return Ok(message(
            StatusCode::BAD_REQUEST,
            "admin::app.catalog.categories.delete-category-root",
        ));
    }

    match delete(id).await {
        Ok(()) => Ok(message(StatusCode::OK, "admin::app.catalog.categories.delete-success")),
        Err(error) => {
            tracing::error!("{error}");

            Ok(message(
                StatusCode::INTERNAL_SERVER_ERROR,
                "admin::app.catalog.categories.delete-failed",
            ))
        }
    }
}

/// `admin.catalog.categories.mass_delete`: stops at the first category that may not be deleted.
pub async fn mass_destroy(Valid(form): Valid<MassDestroyRequest>) -> laravel::Result<Response> {
    for id in form.indices {
        let Some(category) = Category::find(id).await? else {
            continue;
        };

        if !is_deletable(&category).await? {
            return Ok(message(
                StatusCode::BAD_REQUEST,
                "admin::app.catalog.categories.delete-category-root",
            ));
        }

        if let Err(error) = delete(id).await {
            tracing::error!("{error}");

            return Ok(message(
                StatusCode::INTERNAL_SERVER_ERROR,
                "admin::app.catalog.categories.delete-failed",
            ));
        }
    }

    Ok(message(StatusCode::OK, "admin::app.catalog.categories.delete-success"))
}

/// `admin.catalog.categories.mass_update`: the status of each category.
pub async fn mass_update(Valid(form): Valid<MassUpdateRequest>) -> laravel::Result<Response> {
    let status = is_php_boolean_true(&form.value);

    let updated = async {
        for id in &form.indices {
            CategoryMassUpdating { id: *id }.dispatch().await?;

            let mut category = Category::find(*id)
                .await?
                .ok_or_else(|| laravel::Error::msg("Attempt to assign property \"status\" on null"))?;

            category.status = status;

            category.save().await?;

            CategoryMassUpdated { category }.dispatch().await?;
        }

        Ok::<(), laravel::Error>(())
    };

    match updated.await {
        Ok(()) => Ok(message(StatusCode::OK, "admin::app.catalog.categories.update-success")),
        Err(error) => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "message": error.to_string() })),
        )
            .into_response()),
    }
}

/// `CategoryTreeResource`: a node with its children.
fn tree_resource(node: &Value) -> Value {
    json!({
        "id": node["id"],
        "parent_id": node["parent_id"],
        "name": node["name"],
        "slug": node["slug"],
        "url": node["url"],
        "status": node["status"],
        "children": node["children"]
            .as_array()
            .map(|children| children.iter().map(tree_resource).collect::<Vec<_>>())
            .unwrap_or_default(),
    })
}

/// `admin.catalog.categories.tree`: the active categories under the requested channel's root.
pub async fn tree() -> laravel::Result<Json<Value>> {
    let root = core::load()
        .await?
        .requested_channel()
        .and_then(|channel| channel.root_category_id);

    let tree = category::visible_category_tree(root).await?;

    Ok(Json(json!({
        "data": tree.iter().map(tree_resource).collect::<Vec<_>>(),
    })))
}

/// `admin.catalog.categories.search`.
pub async fn search() -> laravel::Result<Json<Value>> {
    let mut params = Map::new();
    params.insert(
        "name".to_owned(),
        request_all().get("query").cloned().unwrap_or(Value::Null),
    );
    params.insert("locale".to_owned(), json!(translator::locale()));

    Ok(Json(category::get_all(&params).await?))
}
