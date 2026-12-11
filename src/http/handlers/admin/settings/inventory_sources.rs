//! Port of `Webkul\Admin\Http\Controllers\Settings\InventorySourceController`.

use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::{Value, json};

use super::{datagrid, message, request_only};
use crate::admin::data_grids::settings::inventory_sources::InventorySourcesDataGrid;
use crate::events::{
    InventorySourceCreated, InventorySourceCreating, InventorySourceDeleted, InventorySourceDeleting,
    InventorySourceUpdated, InventorySourceUpdating,
};
use crate::http::validation::{MaxText, forget_blank_fields};
use crate::inventory as inventory_sources;
use crate::models::inventory::InventorySource;
use crate::support::core::config::is_truthy;
use crate::support::core::rules::{Address, Code, PhoneNumber, PostCode};
use crate::support::translator::trans;
use crate::support::{core, routes};

/// `InventorySourceRequest`.
#[laravel::input]
pub struct InventorySourceRequest {
    #[validate(required, max_length(255), Code)]
    code: String,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(between(-90, 90))]
    latitude: Option<Decimal>,
    #[validate(between(-180, 180))]
    longitude: Option<Decimal>,
    priority: Option<Decimal>,
    #[validate(required, max_length(255))]
    contact_name: String,
    #[validate(required, max_length(255), email)]
    contact_email: String,
    /// PHP's rules read numbers as their digits, so the number may come as a JSON number.
    #[validate(required, MaxText(255), PhoneNumber)]
    contact_number: Value,
    #[validate(required, max_length(255), Address)]
    street: String,
    #[validate(required)]
    country: String,
    #[validate(required, max_length(255))]
    state: String,
    #[validate(required, max_length(255))]
    city: String,
    #[validate(required, max_length(255), PostCode)]
    postcode: String,
}

impl ValidatesRequest for InventorySourceRequest {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let id = request
            .current_route()
            .and_then(|route| route.param("id"))
            .and_then(|id| id.parse::<u32>().ok());

        let unique = Rule::unique(InventorySource::code);

        Ok(rules.field(
            "code",
            [match id {
                Some(id) => unique.ignore(id),
                None => unique,
            }],
        ))
    }
}

const FIELDS: [&str; 16] = [
    "code",
    "name",
    "description",
    "latitude",
    "longitude",
    "priority",
    "contact_name",
    "contact_email",
    "contact_number",
    "contact_fax",
    "country",
    "state",
    "city",
    "street",
    "postcode",
    "status",
];

/// `admin.settings.inventory_sources.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(InventorySourcesDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.settings.inventory-sources.index", ()).into_response())
}

/// `admin.settings.inventory_sources.create`.
pub async fn create() -> laravel::Result<Response> {
    core::current().load_countries().await?;

    Ok(crate::admin_ui::page("admin.settings.inventory-sources.create", ()).into_response())
}

/// `InventorySourceRequest`, the coordinates and priority a form leaves empty left out.
async fn validate_inventory_source(request: &mut Request) -> laravel::Result<InventorySourceRequest> {
    forget_blank_fields(request, &["latitude", "longitude", "priority"]);

    Ok(request.validate().await?)
}

/// `admin.settings.inventory_sources.store`.
pub async fn store(session: Session, mut request: Request) -> laravel::Result<Redirect> {
    validate_inventory_source(&mut request).await?;

    InventorySourceCreating.dispatch().await?;

    let inventory_source = inventory_sources::create(&request_only(&FIELDS)).await?;

    InventorySourceCreated { inventory_source }.dispatch().await?;

    session.flash(
        "success",
        trans("admin::app.settings.inventory-sources.create-success", &[]),
    );

    routes::redirect("admin.settings.inventory_sources.index")
}

/// `admin.settings.inventory_sources.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    let inventory_source = InventorySource::find_or_fail(id).await?;

    core::current().load_countries().await?;

    Ok(crate::admin_ui::page(
        "admin.settings.inventory-sources.edit",
        json!({ "inventorySource": inventory_source }),
    )
    .into_response())
}

/// `admin.settings.inventory_sources.update`: a form without `status` turns the source off.
pub async fn update(session: Session, Params(id): Params<u32>, mut request: Request) -> laravel::Result<Redirect> {
    validate_inventory_source(&mut request).await?;

    InventorySourceUpdating { id }.dispatch().await?;

    let mut data = request_only(&FIELDS);

    if !data.get("status").is_some_and(is_truthy)
        && let Value::Object(data) = &mut data
    {
        data.insert("status".to_owned(), json!(0));
    }

    let inventory_source = inventory_sources::update(&data, id).await?;

    InventorySourceUpdated { inventory_source }.dispatch().await?;

    session.flash(
        "success",
        trans("admin::app.settings.inventory-sources.update-success", &[]),
    );

    routes::redirect("admin.settings.inventory_sources.index")
}

/// `admin.settings.inventory_sources.delete`: the last source is never deleted.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    InventorySource::find_or_fail(id).await?;

    if InventorySource::query().count().await? == 1 {
        let body = json!({ "message": trans("admin::app.settings.inventory-sources.last-delete-error", &[]) });

        return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
    }

    let deleted = async {
        InventorySourceDeleting { id }.dispatch().await?;

        inventory_sources::delete(id).await?;

        InventorySourceDeleted { id }.dispatch().await
    };

    match deleted.await {
        Ok(()) => Ok(message("admin::app.settings.inventory-sources.delete-success").into_response()),
        Err(error) => {
            tracing::error!("{error}");
            let body = json!({
                "message": trans(
                    "admin::app.settings.inventory-sources.delete-failed",
                    &[("name", "admin::app.settings.inventory-sources.index.title")],
                ),
            });

            Ok((StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response())
        }
    }
}
