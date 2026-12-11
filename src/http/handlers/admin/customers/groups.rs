//! Port of `Webkul\Admin\Http\Controllers\Customers\CustomerGroupController`.

use laravel::db::{self, Values, col};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::{Value, json};

use crate::admin::data_grids::customers::groups::GroupDataGrid;
use crate::events::{
    CustomerGroupCreated, CustomerGroupCreating, CustomerGroupDeleted, CustomerGroupDeleting, CustomerGroupUpdated,
    CustomerGroupUpdating,
};
use crate::http::handlers::admin::catalog::request_all;
use crate::http::handlers::admin::settings::datagrid;
use crate::models::customer::{Customer, CustomerGroup};
use crate::support::core::repositories::fill;
use crate::support::core::rules::Code;
use crate::support::translator::trans;

fn message(status: StatusCode, key: &str) -> Response {
    (status, Json(json!({ "message": trans(key, &[]) }))).into_response()
}

/// `admin.customers.groups.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(GroupDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.customers.groups.index", json!({})).into_response())
}

/// The store and update rules: `id` names the group an update keeps its code for.
#[laravel::input]
pub struct GroupRequest {
    id: Option<Value>,
    #[validate(required, max_length(255), Code)]
    code: String,
    #[validate(required, max_length(255))]
    name: String,
}

impl ValidatesRequest for GroupRequest {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let unique = Rule::unique(CustomerGroup::code);

        Ok(rules.field(
            "code",
            [match self.id.as_ref().and_then(fill::integer) {
                Some(id) => unique.ignore(id),
                None => unique,
            }],
        ))
    }
}

/// The group's `code` and `name` from the request.
fn values() -> Values {
    fill::fillable(&Value::Object(request_all()), &["code", "name"])
}

/// `admin.customers.groups.store`: a user defined group.
pub async fn store(request: Request) -> laravel::Result<Response> {
    request.validate::<GroupRequest>().await?;

    CustomerGroupCreating.dispatch().await?;

    let id = db::table("customer_groups")
        .insert_get_id(
            values()
                .set("is_user_defined", true)
                .set("created_at", laravel::now().timestamp())
                .set("updated_at", laravel::now().timestamp()),
            "id",
        )
        .await?;

    let customer_group = CustomerGroup::find_or_fail(u32::try_from(id).unwrap_or_default()).await?;

    CustomerGroupCreated { customer_group }.dispatch().await?;

    Ok(message(
        StatusCode::OK,
        "admin::app.customers.groups.index.create.success",
    ))
}

/// `admin.customers.groups.update`: the group the request's `id` names.
pub async fn update(request: Request) -> laravel::Result<Response> {
    let form = request.validate::<GroupRequest>().await?;

    let id = form
        .id
        .as_ref()
        .and_then(fill::integer)
        .and_then(|id| u32::try_from(id).ok())
        .unwrap_or_default();

    CustomerGroupUpdating { customer_group_id: id }.dispatch().await?;

    CustomerGroup::find_or_fail(id).await?;

    db::table("customer_groups")
        .filter(col("id").eq(id))
        .update(values().set("updated_at", laravel::now().timestamp()))
        .await?;

    let customer_group = CustomerGroup::find_or_fail(id).await?;

    CustomerGroupUpdated { customer_group }.dispatch().await?;

    Ok(message(
        StatusCode::OK,
        "admin::app.customers.groups.index.edit.success",
    ))
}

/// `admin.customers.groups.delete`: refused for the store's own groups and for a group that has
/// customers.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let customer_group = CustomerGroup::find_or_fail(id).await?;

    if !customer_group.is_user_defined {
        return Ok(message(
            StatusCode::BAD_REQUEST,
            "admin::app.customers.groups.index.edit.group-default",
        ));
    }

    if Customer::query()
        .filter(Customer::customer_group_id.eq(id))
        .exists()
        .await?
    {
        return Ok(message(
            StatusCode::BAD_REQUEST,
            "admin::app.customers.groups.customer-associate",
        ));
    }

    CustomerGroupDeleting { customer_group_id: id }.dispatch().await?;

    if db::table("customer_groups")
        .filter(col("id").eq(id))
        .delete()
        .await
        .is_err()
    {
        return Ok(message(
            StatusCode::INTERNAL_SERVER_ERROR,
            "admin::app.customers.groups.index.edit.delete-failed",
        ));
    }

    CustomerGroupDeleted { customer_group_id: id }.dispatch().await?;

    Ok(message(
        StatusCode::OK,
        "admin::app.customers.groups.index.edit.delete-success",
    ))
}
