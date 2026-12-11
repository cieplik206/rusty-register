//! Port of `Webkul\Admin\Http\Controllers\DataGrid\SavedFilterController`: the filters an admin
//! saves on a grid, by the grid's `src`.

use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::{Map, Value, json};

use crate::models::data_grid::SavedFilter;
use crate::support::core;
use crate::support::core::repositories::{self, RepositoryEntityDeleted};
use crate::support::translator::trans;

/// The PHP class the repository's events are named by.
const REPOSITORY: &str = "Webkul\\DataGrid\\Repositories\\SavedFilterRepository";

const TABLE: &str = "datagrid_saved_filters";

/// `SavedFilter::$fillable`.
const FILLABLE: [&str; 4] = ["user_id", "src", "name", "applied"];

/// `name` is unique among the admin's filters of the grid the request names, skipping the filter
/// being updated.
#[laravel::input]
pub struct SavedFilterForm {
    #[validate(required, max_length(255))]
    name: String,
}

impl ValidatesRequest for SavedFilterForm {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let ignored = request.route("id").and_then(|id| id.parse::<u64>().ok());

        Ok(rules.field(
            "name",
            [Rule::unique(SavedFilter::name)
                .filter(SavedFilter::src.eq(input_text("src")))
                .filter(SavedFilter::user_id.eq(admin_id()))
                .ignore(ignored)],
        ))
    }
}

/// `admin.datagrid.saved_filters.store`.
pub async fn store(Valid(_form): Valid<SavedFilterForm>) -> laravel::Result<Json<Value>> {
    let input = core::current().request().input.clone();

    let attributes = json!({
        "user_id": admin_id(),
        "name": input.get("name").cloned().unwrap_or_default(),
        "src": input.get("src").cloned().unwrap_or_default(),
        "applied": applied(input.get("applied").cloned().unwrap_or_default())?,
    });

    let id = repositories::create_row(REPOSITORY, TABLE, &FILLABLE, &attributes).await?;

    Ok(Json(json!({
        "data": SavedFilter::find_or_fail(id).await?,
        "message": trans("admin::app.components.datagrid.toolbar.filter.saved-success", &[]),
    })))
}

/// `admin.datagrid.saved_filters.index`: the admin's filters of the grid the request names.
pub async fn index() -> laravel::Result<Json<Value>> {
    let src = core::current().request().input.get("src").cloned().unwrap_or_default();

    let mut query = SavedFilter::query().filter(SavedFilter::user_id.eq(admin_id()));

    query = match src {
        Value::Null => query.filter(col("src").is_null()),
        src => query.filter(SavedFilter::src.eq(text(&src))),
    };

    Ok(Json(json!({ "data": query.get().await? })))
}

/// `admin.datagrid.saved_filters.update`: an empty `404` when the filter is not the admin's.
pub async fn update(Params(id): Params<u64>, Valid(_form): Valid<SavedFilterForm>) -> laravel::Result<Response> {
    let owned = SavedFilter::query()
        .filter(SavedFilter::id.eq(id))
        .filter(SavedFilter::user_id.eq(admin_id()))
        .first()
        .await?;

    if owned.is_none() {
        return Ok((StatusCode::NOT_FOUND, Json(json!([]))).into_response());
    }

    let mut attributes: Map<String, Value> = Map::new();

    for (key, value) in &core::current().request().input {
        if ["name", "src", "applied"].contains(&key.as_str()) {
            attributes.insert(key.clone(), value.clone());
        }
    }

    if let Some(value) = attributes.remove("applied") {
        attributes.insert("applied".to_owned(), applied(value)?);
    }

    repositories::update_row(REPOSITORY, TABLE, &FILLABLE, &Value::Object(attributes), id).await?;

    Ok(Json(json!({
        "data": SavedFilter::find_or_fail(id).await?,
        "message": trans("admin::app.components.datagrid.toolbar.filter.updated-success", &[]),
    }))
    .into_response())
}

/// `admin.datagrid.saved_filters.destroy`: deletes the filter when it is the admin's.
pub async fn destroy(Params(id): Params<u64>) -> laravel::Result<Json<Value>> {
    let deleted = db::table(TABLE)
        .filter(col("id").eq(id))
        .filter(col("user_id").eq(admin_id()))
        .delete()
        .await?;

    RepositoryEntityDeleted {
        repository: REPOSITORY,
        id,
    }
    .dispatch()
    .await?;

    let key = if deleted == 0 {
        "admin::app.components.datagrid.toolbar.filter.delete-error"
    } else {
        "admin::app.components.datagrid.toolbar.filter.delete-success"
    };

    Ok(Json(json!({ "message": trans(key, &[]) })))
}

/// `auth()->guard('admin')->user()->id`.
fn admin_id() -> u32 {
    core::current().admin().map(|admin| admin.id).unwrap_or_default()
}

/// The `json` cast of `applied`: any value but null is stored encoded.
fn applied(value: Value) -> laravel::Result<Value> {
    Ok(match value {
        Value::Null => Value::Null,
        value => Value::String(serde_json::to_string(&value)?),
    })
}

/// A request value as the string PHP concatenates it into the `unique` rule.
fn input_text(key: &str) -> String {
    core::current().request().input.get(key).map(text).unwrap_or_default()
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(true) => "1".to_owned(),
        Value::Null | Value::Bool(false) => String::new(),
        other => other.to_string(),
    }
}
