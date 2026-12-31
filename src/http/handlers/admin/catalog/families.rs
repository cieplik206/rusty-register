//! Port of `Webkul\Admin\Http\Controllers\Catalog\AttributeFamilyController`.

use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, Validate, ValidatesRequest};
use serde_json::{Map, Value, json};

use super::request_all;
use crate::admin::data_grids::catalog::families::AttributeFamilyDataGrid;
use crate::attribute::families;
use crate::events::{
    AttributeFamilyCreated, AttributeFamilyCreating, AttributeFamilyDeleted, AttributeFamilyDeleting,
    AttributeFamilyUpdated, AttributeFamilyUpdating,
};
use crate::http::handlers::admin::settings::datagrid;
use crate::models::attribute::{Attribute, AttributeFamily, AttributeGroup};
use crate::models::product::Product;
use crate::support::core;
use crate::support::core::rules::Code;
use crate::support::routes;
use crate::support::translator::trans;

/// The rules of each `attribute_groups.*` entry.
#[derive(Validate)]
struct GroupRules {
    #[validate(required, max_length(255))]
    code: Option<Value>,
    #[validate(required, max_length(255))]
    name: Option<Value>,
    #[validate(required, one_of(["1", "2"]))]
    column: Option<Value>,
}

/// `attribute_groups.*` over the group keys the editor sends (ids, or `group_*` for new ones), or
/// over a JSON list's indexes.
fn group_rules(rules: Rules) -> Rules {
    let rules = rules.each::<GroupRules>("attribute_groups");

    if core::current()
        .request()
        .input
        .get("attribute_groups")
        .is_some_and(Value::is_array)
    {
        rules
    } else {
        rules.keyed("attribute_groups")
    }
}

/// `store`'s rules.
#[laravel::input]
pub struct StoreFamily {
    #[validate(required, max_length(255), unique(AttributeFamily::code), Code)]
    code: Option<String>,
    #[validate(required, max_length(255))]
    name: Option<Value>,
}

impl ValidatesRequest for StoreFamily {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(group_rules(rules))
    }
}

/// `update`'s rules.
#[laravel::input]
pub struct UpdateFamily {
    #[validate(required, max_length(255), Code)]
    code: Option<String>,
    #[validate(required, max_length(255))]
    name: Option<Value>,
}

impl ValidatesRequest for UpdateFamily {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let id = request
            .current_route()
            .and_then(|route| route.param("id"))
            .and_then(|id| id.parse::<u32>().ok())
            .unwrap_or_default();

        Ok(group_rules(
            rules.field("code", [Rule::unique(AttributeFamily::code).ignore(id)]),
        ))
    }
}

/// `admin.catalog.families.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(AttributeFamilyDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.catalog.families.index", ()).into_response())
}

/// `$attributeFamily->attribute_groups->groupBy('column')`: the family's groups by column, each
/// with its attributes in position order (`attribute_groups.custom_attributes`).
async fn column_groups(family_id: u32) -> laravel::Result<Map<String, Value>> {
    let groups = AttributeGroup::query()
        .filter(AttributeGroup::attribute_family_id.eq(family_id))
        .order_by(AttributeGroup::column)
        .order_by(AttributeGroup::position)
        .get()
        .await?;

    let mut by_column = Map::new();

    for group in groups {
        let mappings: Vec<(u32, Option<i32>)> = db::table("attribute_group_mappings")
            .filter(col("attribute_group_id").eq(group.id))
            .order_by("position")
            .select(["attribute_id", "position"])
            .get()
            .await?;

        let mut attributes = Vec::new();

        for (attribute_id, position) in mappings {
            let Some(attribute) = Attribute::find(attribute_id).await? else {
                continue;
            };

            let mut attribute = serde_json::to_value(attribute)?;
            attribute["pivot"] = json!({
                "attribute_group_id": group.id,
                "attribute_id": attribute_id,
                "position": position,
            });
            attributes.push(attribute);
        }

        let column = group.column.to_string();
        let mut group = serde_json::to_value(group)?;
        group["custom_attributes"] = Value::Array(attributes);

        if let Value::Array(groups) = by_column.entry(column).or_insert_with(|| json!([])) {
            groups.push(group);
        }
    }

    Ok(by_column)
}

/// `$attributeFamily` with what the forms read of it.
async fn family_data(family: &AttributeFamily) -> laravel::Result<Value> {
    let mut data = serde_json::to_value(family)?;
    data["column_groups"] = Value::Object(column_groups(family.id).await?);

    Ok(data)
}

/// `AttributeRepository::all(['id', 'code', 'admin_name', 'type', 'is_user_defined'])`.
async fn custom_attributes() -> laravel::Result<Value> {
    let attributes: Vec<(u32, String, String, String, bool)> = db::table("attributes")
        .select(["id", "code", "admin_name", "type", "is_user_defined"])
        .order_by("id")
        .get()
        .await?;

    Ok(Value::Array(
        attributes
            .into_iter()
            .map(|(id, code, admin_name, r#type, is_user_defined)| {
                json!({
                    "id": id,
                    "code": code,
                    "admin_name": admin_name,
                    "type": r#type,
                    "is_user_defined": is_user_defined,
                })
            })
            .collect(),
    ))
}

/// `admin.catalog.families.create`: the default family's groups, or the first family's, as the
/// template.
pub async fn create() -> laravel::Result<Response> {
    let family = match AttributeFamily::first_where(AttributeFamily::code.eq(AttributeFamily::DEFAULT_CODE)).await? {
        Some(family) => Some(family),
        None => AttributeFamily::query().order_by(AttributeFamily::id).first().await?,
    };

    let family = match &family {
        Some(family) => family_data(family).await?,
        None => Value::Null,
    };

    Ok(crate::admin_ui::page(
        "admin.catalog.families.create",
        json!({
            "attributeFamily": family,
            "customAttributes": custom_attributes().await?,
        }),
    )
    .into_response())
}

/// `request($key)`.
fn input(key: &str) -> Value {
    request_all().get(key).cloned().unwrap_or(Value::Null)
}

/// `admin.catalog.families.store`.
pub async fn store(session: Session, Valid(_form): Valid<StoreFamily>) -> laravel::Result<Redirect> {
    AttributeFamilyCreating {}.dispatch().await?;

    let attribute_family = families::create(json!({
        "attribute_groups": input("attribute_groups"),
        "code": input("code"),
        "name": input("name"),
    }))
    .await?;

    AttributeFamilyCreated { attribute_family }.dispatch().await?;

    session.flash("success", trans("admin::app.catalog.families.create-success", &[]));

    routes::redirect("admin.catalog.families.index")
}

/// `admin.catalog.families.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    let family = AttributeFamily::find_or_fail(id).await?;

    Ok(crate::admin_ui::page(
        "admin.catalog.families.edit",
        json!({
            "attributeFamily": family_data(&family).await?,
            "customAttributes": custom_attributes().await?,
        }),
    )
    .into_response())
}

/// `admin.catalog.families.update`: the code never changes.
pub async fn update(
    session: Session,
    Params(id): Params<u32>,
    Valid(_form): Valid<UpdateFamily>,
) -> laravel::Result<Redirect> {
    AttributeFamilyUpdating { id }.dispatch().await?;

    let attribute_family = families::update(
        json!({
            "attribute_groups": input("attribute_groups"),
            "name": input("name"),
        }),
        id,
    )
    .await?;

    AttributeFamilyUpdated { attribute_family }.dispatch().await?;

    session.flash("success", trans("admin::app.catalog.families.update-success", &[]));

    routes::redirect("admin.catalog.families.index")
}

/// `admin.catalog.families.delete`: neither the default family nor one with products is deleted.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let family = AttributeFamily::find_or_fail(id).await?;

    if family.code == AttributeFamily::DEFAULT_CODE {
        let body = json!({ "message": trans("admin::app.catalog.families.default-delete-error", &[]) });

        return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
    }

    if Product::query()
        .filter(Product::attribute_family_id.eq(id))
        .count()
        .await?
        > 0
    {
        let body = json!({ "message": trans("admin::app.catalog.families.attribute-product-error", &[]) });

        return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
    }

    let deleted = async {
        AttributeFamilyDeleting { id }.dispatch().await?;

        families::delete(id).await?;

        AttributeFamilyDeleted { id }.dispatch().await
    };

    match deleted.await {
        Ok(()) => {
            Ok(Json(json!({ "message": trans("admin::app.catalog.families.delete-success", &[]) })).into_response())
        }
        Err(error) => {
            tracing::error!("{error}");

            let body = json!({
                "message": trans(
                    "admin::app.catalog.families.delete-failed",
                    &[("name", "admin::app.catalog.families.family")],
                ),
            });

            Ok((StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response())
        }
    }
}
