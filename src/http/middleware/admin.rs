//! The `admin` middleware group of Bagisto's panel: `Webkul\User\Http\Middleware\Bouncer` and
//! `Webkul\Core\Http\Middleware\NoCacheMiddleware`.

use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::http::auth::admin as auth;
use crate::models::user::PermissionType;
use crate::support::{acl, core, routes, translator};

/// Routes any signed-in admin may use, whatever their role.
const UNRESTRICTED_ROUTES: &[&str] = &[
    "admin.account.edit",
    "admin.account.update",
    "admin.command_palette.index",
    "admin.datagrid.look_up",
    "admin.datagrid.saved_filters.destroy",
    "admin.datagrid.saved_filters.index",
    "admin.datagrid.saved_filters.store",
    "admin.datagrid.saved_filters.update",
    "admin.help.index",
    "admin.magic_ai.content",
    "admin.magic_ai.image",
    "admin.notification.get_notification",
    "admin.notification.index",
    "admin.notification.read_all",
    "admin.notification.viewed_notification",
    "admin.settings.users.destroy",
    "admin.tinymce.upload",
    "admin.two_factor.disable",
    "admin.two_factor.enable",
];

/// Routes the two-factor flow and logout need before the admin has passed every check.
const OPEN_ROUTES: &[&str] = &[
    "admin.two_factor.setup",
    "admin.two_factor.verify.form",
    "admin.two_factor.verify.store",
    "admin.session.destroy",
];

/// Lets signed-in, active admins through to the routes their role grants.
#[middleware]
pub async fn bouncer(request: Request, next: Next) -> laravel::Result<Response> {
    guard(request, next, true).await
}

/// The bouncer of the routes packages add to the panel ([`crate::admin_ui::admin_routes`]):
/// signed-in, active admins who passed two-factor authentication. The core's ACL names no
/// package route, so each handler checks the permission it needs itself, with
/// [`crate::admin_ui::authorize`].
#[middleware]
pub async fn package_bouncer(request: Request, next: Next) -> laravel::Result<Response> {
    guard(request, next, false).await
}

async fn guard(request: Request, next: Next, check_acl: bool) -> laravel::Result<Response> {
    let core = core::current();
    let route = core.request().route_name.clone().unwrap_or_default();

    if OPEN_ROUTES.contains(&route.as_str()) {
        return Ok(next.run(request).await);
    }

    let session = request.session()?;
    let Some(admin) = auth::user(session).await? else {
        return Ok(routes::redirect("admin.session.create")?.into_response());
    };

    if !admin.status {
        auth::logout(session);
        return Ok(routes::redirect("admin.session.create")?.into_response());
    }

    let Some(role) = admin.role.try_loaded() else {
        laravel::abort!(401, "This action is unauthorized.");
    };

    if role.permission_type != PermissionType::All {
        if role.permission_keys().is_empty() {
            auth::logout(session);
            session.flash("error", translator::trans("admin::app.error.403.message", &[]));
            return Ok(routes::redirect("admin.session.create")?.into_response());
        }

        if check_acl && !UNRESTRICTED_ROUTES.contains(&route.as_str()) {
            let allowed = acl::roles()
                .get(&route)
                .is_some_and(|permission| role.permission_keys().iter().any(|key| key == permission));
            if !allowed {
                laravel::abort!(401, "This action is unauthorized.");
            }
        }
    }

    if admin.two_factor_enabled && !passed_two_factor(session, admin.id) {
        let target = if admin.two_factor_secret.is_some() {
            "admin.two_factor.verify.form"
        } else {
            "admin.two_factor.setup"
        };
        return Ok(routes::redirect(target)?.into_response());
    }

    Ok(next.run(request).await)
}

fn passed_two_factor(session: &Session, admin_id: u32) -> bool {
    let passed = session.get::<serde_json::Value>("two_factor_passed_for");
    let passed = match passed {
        Some(serde_json::Value::Number(number)) => number.as_u64(),
        Some(serde_json::Value::String(text)) => text.parse::<u64>().ok(),
        _ => None,
    };
    passed.is_some_and(|id| id == u64::from(admin_id))
}

/// Keeps browsers from caching admin pages.
#[middleware]
pub async fn no_cache(request: Request, next: Next) -> Response {
    next.run(request).await.with_headers([
        ("cache-control", "no-store, no-cache, must-revalidate, max-age=0"),
        ("pragma", "no-cache"),
        ("expires", "0"),
    ])
}
