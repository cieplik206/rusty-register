//! Port of `Webkul\Admin\Http\Controllers\Settings\UserController` and its `UserForm` request.

use laravel::db::{self, Values, col};
use laravel::hash;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::{Field, Rule, RuleError, Rules, ValidatesRequest, ValidationRule};
use serde_json::{Value, json};

use super::{datagrid, message, request_only};
use crate::admin::data_grids::settings::users::UserDataGrid;
use crate::events::{
    AdminCreated, AdminCreating, AdminDeleted, AdminDeleting, AdminPasswordUpdated, AdminUpdated, AdminUpdating,
};
use crate::http::input::Submitted;
use crate::http::validation::{Mimes, forget_blank_fields};
use crate::models::user::{Admin, PermissionType, Role};
use crate::support::core;
use crate::support::core::config::{display, is_truthy};
use crate::support::translator::trans;
use crate::user::admins::AdminRepository;
use crate::user::bouncer;

/// `UserForm`'s closure on `role_id`: a role the signed-in admin may grant.
struct GrantableRole;

impl ValidationRule for GrantableRole {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let id = match field.value.map(Submitted::of) {
            Some(Submitted::Number(number)) => number.as_u64(),
            Some(Submitted::String(text)) => text.trim().parse().ok(),
            _ => None,
        };

        let role = match id.and_then(|id| u32::try_from(id).ok()) {
            Some(id) => Role::find(id).await?,
            None => None,
        };

        if bouncer::can_grant_role(bouncer::signed_in_role().as_ref(), role.as_ref()) {
            Ok(())
        } else {
            Err(field.reject(trans("admin::app.settings.users.role-not-grantable", &[])))
        }
    }
}

/// `UserForm`.
#[laravel::input]
pub struct UserForm {
    id: Option<u32>,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255), email)]
    email: String,
    #[validate(min_length(6), confirmed)]
    password: Option<String>,
    #[validate(required_with(password), same(password))]
    password_confirmation: Option<String>,
    status: Option<Value>,
    #[validate(bail, required, exists(Role::id), GrantableRole)]
    #[validate(invalid = "The :attribute field must be an integer.")]
    role_id: u32,
    image: Option<Vec<UploadedFile>>,
}

impl ValidatesRequest for UserForm {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let unique = Rule::unique(Admin::email);

        Ok(rules
            .field(
                "email",
                [match self.id {
                    Some(id) => unique.ignore(id),
                    None => unique,
                }],
            )
            .each_value(
                "image",
                (
                    Rule::custom(Mimes(&["jpeg", "jpg", "png", "gif"])),
                    Rule::max_kilobytes(10000),
                ),
            )
            .item_label("image", trans("admin::app.components.media.images.image", &[])))
    }
}

/// `UserForm` of the request. An `image` that is no list of uploads, such as the `image.image`
/// entry that keeps the current image, holds no file for `image.*` to check, so it is left out.
async fn validate_user_form(mut request: Request) -> laravel::Result<UserForm> {
    forget_blank_fields(&mut request, &["id", "image"]);

    request.transform_input(|input| {
        if input
            .get("image")
            .is_some_and(|image| !matches!(image, Value::Array(_) | Value::Null))
        {
            input.remove("image");
        }
    });

    Ok(request.validate::<UserForm>().await?)
}

/// The signed-in admin.
fn signed_in_admin() -> Option<std::sync::Arc<Admin>> {
    core::try_current()?.admin()
}

/// `getGrantableRoles()`: the roles the signed-in admin may grant.
async fn grantable_roles() -> laravel::Result<Vec<Role>> {
    let signed_in_role = bouncer::signed_in_role();

    Ok(Role::query()
        .get()
        .await?
        .into_iter()
        .filter(|role| bouncer::can_grant_role(signed_in_role.as_ref(), Some(role)))
        .collect())
}

/// An admin with their role, or a `404`.
async fn find_admin(id: u32) -> laravel::Result<Admin> {
    Admin::query()
        .with(Admin::role)
        .filter(Admin::id.eq(id))
        .first()
        .await?
        .or_abort(404)
}

/// `abortUnlessManageable($user)`: a `403` unless the signed-in admin holds every permission of
/// the user's role.
fn abort_unless_manageable(user: &Admin) -> laravel::Result<()> {
    if bouncer::can_grant_role(bouncer::signed_in_role().as_ref(), user.role.try_loaded()) {
        Ok(())
    } else {
        Err(laravel::abort_with(
            403,
            trans("admin::app.settings.users.user-not-manageable", &[]),
        ))
    }
}

/// `$admin->image = current(request()->file('image'))->store('admins/'.$admin->id); $admin->save()`.
async fn save_image(id: u32, image: Option<String>) -> laravel::Result<()> {
    db::table("admins")
        .filter(col("id").eq(id))
        .update(Values::new().set("image", image).set("updated_at", laravel::now()))
        .await?;

    Ok(())
}

/// `admin.settings.users.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(UserDataGrid::data_grid().await?).await;
    }

    let roles = grantable_roles().await?;

    Ok(crate::admin_ui::page("admin.settings.users.index", json!({ "roles": roles })).into_response())
}

/// `admin.settings.users.store`.
pub async fn store(admins: Inject<AdminRepository>, request: Request) -> laravel::Result<Json<Value>> {
    let form = validate_user_form(request).await?;

    let mut data = request_only(&[
        "name",
        "email",
        "password",
        "password_confirmation",
        "role_id",
        "status",
    ]);

    if let Value::Object(data) = &mut data
        && let Some(password) = data.get("password").filter(|password| is_truthy(password))
    {
        let password = hash::make(display(password)).await?;
        data.insert("password".to_owned(), json!(password.as_str()));
        data.insert("api_token".to_owned(), json!(laravel::str::random(80)));
    }

    AdminCreating.dispatch().await?;

    let admin = admins.create(&data).await?;

    if let Some(file) = form.image.and_then(|files| files.into_iter().next()) {
        let path = file.store(format!("admins/{}", admin.id)).await?;
        save_image(admin.id, Some(path)).await?;
    }

    AdminCreated {
        admin: Admin::find_or_fail(admin.id).await?,
    }
    .dispatch()
    .await?;

    Ok(message("admin::app.settings.users.create-success"))
}

/// `admin.settings.users.edit`: the user with the roles the signed-in admin may assign them.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let user = find_admin(id).await?;

    abort_unless_manageable(&user)?;

    let mut user_json = serde_json::to_value(&user)?;
    if let Value::Object(user_json) = &mut user_json {
        user_json.insert("role".to_owned(), serde_json::to_value(user.role.try_loaded())?);
        user_json.insert(
            "image_url".to_owned(),
            json!(user.image.as_deref().map(crate::support::storage::url)),
        );
    }

    Ok(Json(json!({
        "roles": grantable_roles().await?,
        "user": user_json,
    })))
}

/// `cannotChangeRedirectResponse($columnName)`'s flash; the handler answers with the update
/// message all the same.
fn cannot_change(session: &Session, column: &str) -> Json<Value> {
    session.flash(
        "error",
        trans("admin::app.settings.users.cannot-change", &[("name", column)]),
    );

    message("admin::app.settings.users.update-success")
}

/// `admin.settings.users.update`: the last active admin with all access keeps their status, and
/// the last admin with all access keeps their role.
pub async fn update(
    session: Session,
    admins: Inject<AdminRepository>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let form = validate_user_form(request).await?;
    let id = form.id.or_abort(404)?;
    let user = find_admin(id).await?;

    abort_unless_manageable(&user)?;

    let mut data = json!({
        "name": form.name,
        "email": form.email,
        "role_id": form.role_id,
    });

    let password_changed = form.password.as_deref().is_some_and(|password| !password.is_empty());

    if let Some(password) = form.password.as_deref().filter(|password| !password.is_empty()) {
        data["password"] = json!(hash::make(password).await?.as_str());
    }

    let status = form.status.as_ref().is_some_and(|status| !status.is_null());
    data["status"] = json!(status);

    let signed_in_id = signed_in_admin().map(|admin| admin.id);
    if !status
        && user.status
        && signed_in_id == Some(id)
        && admins.count_admins_with_all_access_and_active_status().await? == 1
    {
        return Ok(cannot_change(&session, "status"));
    }

    let is_role_changed = user
        .role
        .try_loaded()
        .is_some_and(|role| role.permission_type == PermissionType::All)
        && form.role_id != user.role_id;

    if is_role_changed && admins.count_admins_with_all_access().await? == 1 {
        return Ok(cannot_change(&session, "role"));
    }

    AdminUpdating { id }.dispatch().await?;

    let admin = admins.update(&data, id).await?;

    let keeps_image = core::current()
        .request()
        .input
        .get("image")
        .and_then(|image| image.get("image"))
        .is_some();

    match form.image.and_then(|files| files.into_iter().next()) {
        Some(file) => {
            let path = file.store(format!("admins/{}", admin.id)).await?;
            save_image(admin.id, Some(path)).await?;
        }
        None if !keeps_image => save_image(admin.id, None).await?,
        None => {}
    }

    let admin = Admin::find_or_fail(admin.id).await?;

    if password_changed {
        AdminPasswordUpdated { admin: admin.clone() }.dispatch().await?;
    }

    AdminUpdated { admin }.dispatch().await?;

    Ok(message("admin::app.settings.users.update-success"))
}

/// `admin.settings.users.delete`: neither the last admin nor the signed-in one.
pub async fn destroy(admins: Inject<AdminRepository>, Params(id): Params<u32>) -> laravel::Result<Response> {
    if admins.count().await? == 1 {
        let body = json!({ "message": trans("admin::app.settings.users.last-delete-error", &[]) });

        return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
    }

    if signed_in_admin().is_some_and(|admin| admin.id == id) {
        let body = json!({ "message": trans("admin::app.settings.users.delete-self-error", &[]) });

        return Ok((StatusCode::FORBIDDEN, Json(body)).into_response());
    }

    abort_unless_manageable(&find_admin(id).await?)?;

    let deleted = async {
        AdminDeleting { id }.dispatch().await?;

        admins.delete(id).await?;

        AdminDeleted { id }.dispatch().await
    };

    match deleted.await {
        Ok(()) => Ok(message("admin::app.settings.users.delete-success").into_response()),
        Err(error) => {
            tracing::error!("{error}");

            Ok((
                StatusCode::INTERNAL_SERVER_ERROR,
                message("admin::app.settings.users.delete-failed"),
            )
                .into_response())
        }
    }
}

/// `admin.settings.users.destroy`: the signed-in admin deletes their own account once they
/// confirm their password.
pub async fn destroy_self(admins: Inject<AdminRepository>) -> laravel::Result<Response> {
    let admin = signed_in_admin().or_abort(401)?;
    let password = core::current()
        .request()
        .input
        .get("password")
        .map(display)
        .unwrap_or_default();

    let confirmed = match admin.password.as_ref() {
        Some(stored) => hash::check(&password, stored).await,
        None => false,
    };

    if !confirmed {
        let body = json!({ "message": trans("admin::app.settings.users.incorrect-password", &[]) });

        return Ok((StatusCode::NOT_FOUND, Json(body)).into_response());
    }

    if admins.count().await? == 1 {
        let body = json!({ "message": trans("admin::app.settings.users.last-delete-error", &[]) });

        return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
    }

    AdminDeleting { id: admin.id }.dispatch().await?;

    admins.delete(admin.id).await?;

    AdminDeleted { id: admin.id }.dispatch().await?;

    Ok(Json(json!({
        "redirectUrl": crate::support::routes::url("admin.session.create", vec![])?,
        "message": trans("admin::app.settings.users.delete-success", &[]),
    }))
    .into_response())
}
