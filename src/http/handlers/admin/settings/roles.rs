//! Port of `Webkul\Admin\Http\Controllers\Settings\RoleController`.

use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use super::{datagrid, message, request_only};
use crate::admin::data_grids::settings::roles::RolesDataGrid;
use crate::events::{RoleCreated, RoleCreating, RoleDeleted, RoleDeleting, RoleUpdated, RoleUpdating};
use crate::models::user::{Admin, PermissionType, Role};
use crate::support::core::config::display;
use crate::support::translator::trans;
use crate::support::{core, routes};
use crate::user::admins::AdminRepository;
use crate::user::{bouncer, roles};

/// The rules `store` and `update` validate a role with.
#[laravel::input]
#[validate(anyone)]
pub struct RoleRequest {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, one_of(["all", "custom"]))]
    permission_type: String,
    #[validate(required, max_length(255))]
    description: String,
    permissions: Option<Vec<String>>,
}

/// `request($key)` of the current request.
fn input(key: &str) -> Option<Value> {
    core::current().request().input.get(key).cloned()
}

/// `bouncer()->canGrantPermissions(request('permission_type'), (array) request('permissions'))`.
fn can_grant_requested_permissions() -> bool {
    let permission_type = input("permission_type").map(|value| display(&value));

    bouncer::can_grant_permissions(
        bouncer::signed_in_role().as_ref(),
        permission_type.as_deref(),
        &bouncer::permission_list(input("permissions").as_ref()),
    )
}

/// `cannotGrantRedirectResponse()`: back to the roles with an error, when the admin would grant
/// permissions they do not hold.
fn cannot_grant_redirect(session: &Session) -> laravel::Result<Redirect> {
    session.flash(
        "error",
        trans("admin::app.settings.roles.permissions-not-grantable", &[]),
    );

    routes::redirect("admin.settings.roles.index")
}

/// `admin.settings.roles.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(RolesDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.settings.roles.index", ()).into_response())
}

/// `admin.settings.roles.create`.
pub async fn create() -> laravel::Result<Response> {
    Ok(crate::admin_ui::page(
        "admin.settings.roles.create",
        json!({ "grantableAclItems": bouncer::grantable_acl_items_json() }),
    )
    .into_response())
}

/// `admin.settings.roles.store`: a custom role must name its permissions, checked once the
/// other rules pass.
pub async fn store(session: Session, Valid(form): Valid<RoleRequest>) -> laravel::Result<Redirect> {
    if form.permission_type == "custom" && form.permissions.as_ref().is_none_or(Vec::is_empty) {
        let mut errors = InvalidInput::new();
        errors.add(
            "permissions",
            trans("validation.required", &[("attribute", "permissions")]),
        );

        return Err(errors.into());
    }

    if !can_grant_requested_permissions() {
        return cannot_grant_redirect(&session);
    }

    RoleCreating.dispatch().await?;

    let role = roles::create(&request_only(&[
        "name",
        "description",
        "permission_type",
        "permissions",
    ]))
    .await?;

    RoleCreated { role }.dispatch().await?;

    session.flash("success", trans("admin::app.settings.roles.create-success", &[]));

    routes::redirect("admin.settings.roles.index")
}

/// `admin.settings.roles.edit`.
pub async fn edit(session: Session, Params(id): Params<u32>) -> laravel::Result<Response> {
    let role = Role::find_or_fail(id).await?;

    if !bouncer::can_grant_role(bouncer::signed_in_role().as_ref(), Some(&role)) {
        return Ok(cannot_grant_redirect(&session)?.into_response());
    }

    Ok(crate::admin_ui::page(
        "admin.settings.roles.edit",
        json!({ "role": role, "grantableAclItems": bouncer::grantable_acl_items_json() }),
    )
    .into_response())
}

/// `admin.settings.roles.update`: the last admin with all access keeps a role with all access.
pub async fn update(
    session: Session,
    admins: Inject<AdminRepository>,
    Params(id): Params<u32>,
    Valid(_form): Valid<RoleRequest>,
) -> laravel::Result<Redirect> {
    let role = Role::find_or_fail(id).await?;

    if !bouncer::can_grant_role(bouncer::signed_in_role().as_ref(), Some(&role)) || !can_grant_requested_permissions() {
        return cannot_grant_redirect(&session);
    }

    let is_changed_from_all = input("permission_type").is_some_and(|value| display(&value) == "custom")
        && role.permission_type == PermissionType::All;

    if is_changed_from_all && admins.count_admins_with_all_access().await? == 1 {
        session.flash("error", trans("admin::app.settings.roles.being-used", &[]));

        return routes::redirect("admin.settings.roles.index");
    }

    let mut data = request_only(&["name", "description", "permission_type"]);
    if let Value::Object(data) = &mut data {
        data.insert(
            "permissions".to_owned(),
            input("permissions").unwrap_or_else(|| json!([])),
        );
    }

    RoleUpdating { id }.dispatch().await?;

    let role = roles::update(&data, id).await?;

    RoleUpdated { role }.dispatch().await?;

    session.flash("success", trans("admin::app.settings.roles.update-success", &[]));

    routes::redirect("admin.settings.roles.index")
}

/// `admin.settings.roles.delete`: a role in use, or the last one, is never deleted.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let role = Role::find_or_fail(id).await?;

    if !bouncer::can_grant_role(bouncer::signed_in_role().as_ref(), Some(&role)) {
        let body = json!({ "message": trans("admin::app.settings.roles.permissions-not-grantable", &[]) });

        return Ok((StatusCode::FORBIDDEN, Json(body)).into_response());
    }

    if Admin::query().filter(Admin::role_id.eq(role.id)).count().await? >= 1 {
        let body = json!({
            "message": trans(
                "admin::app.settings.roles.being-used",
                &[
                    ("name", "admin::app.settings.roles.index.title"),
                    ("source", "admin::app.settings.roles.index.admin-user"),
                ],
            ),
        });

        return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
    }

    if Role::query().count().await? == 1 {
        let body = json!({ "message": trans("admin::app.settings.roles.last-delete-error", &[]) });

        return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
    }

    let deleted = async {
        RoleDeleting { id }.dispatch().await?;

        roles::delete(id).await?;

        RoleDeleted { id }.dispatch().await
    };

    match deleted.await {
        Ok(()) => Ok(message("admin::app.settings.roles.delete-success").into_response()),
        Err(error) => {
            tracing::error!("{error}");

            Ok((
                StatusCode::INTERNAL_SERVER_ERROR,
                message("admin::app.settings.roles.delete-failed"),
            )
                .into_response())
        }
    }
}
