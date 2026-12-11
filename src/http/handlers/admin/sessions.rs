//! Signing staff in and out: Bagisto's `Admin\Http\Controllers\User\SessionController`.

use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{InvalidInput, ValidRequest};

use crate::http::auth::admin as auth;
use crate::models::user::Admin;
use crate::support::{acl, core, routes, translator};

/// `admin.session.create`.
pub async fn create(session: Session) -> laravel::Result<Response> {
    if auth::check(&session).await? {
        return Ok(routes::redirect("admin.dashboard.index")?.into_response());
    }

    let previous = core::current().request().previous_url.clone();
    let intended = match previous {
        Some(previous) if routes::is_panel_url(&previous) => previous,
        _ => routes::url("admin.dashboard.index", vec![])?,
    };
    session.put("url.intended", intended);

    Ok(crate::admin_ui::page("admin.users.sessions.create", ()).into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: String,
}

/// `admin.session.store`.
pub async fn store(session: Session, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("{}|{}", login.email.to_lowercase(), login.request().ip());

    if let Err(too_many) = rate_limit::check(&key, limit).await? {
        let seconds = too_many.retry_after().as_secs().max(1);
        let minutes = seconds.div_ceil(60);
        let mut errors = InvalidInput::new();
        errors.add(
            "email",
            translator::trans(
                "auth.throttle",
                &[("seconds", &seconds.to_string()), ("minutes", &minutes.to_string())],
            ),
        );
        return Ok(Redirect::back().with_errors(errors));
    }

    let Some(admin) = auth::attempt(&session, &login.email, &login.password).await? else {
        rate_limit::hit(&key, limit).await?;
        session.flash("error", translator::trans("admin::app.settings.users.login-error", &[]));
        return Ok(Redirect::back());
    };

    rate_limit::clear(&key).await?;
    session.forget("two_factor_passed_for");

    if !admin.status {
        session.flash(
            "warning",
            translator::trans("admin::app.settings.users.activate-warning", &[]),
        );
        auth::logout(&session);
        return routes::redirect("admin.session.create");
    }

    let admin = auth::user(&session).await?;
    if !auth::has_permission(admin.as_ref(), "dashboard") {
        return redirect_to_first_accessible_route(admin.as_ref(), &session);
    }

    intended(&session)
}

/// `admin.session.destroy`.
pub async fn destroy(session: Session) -> laravel::Result<Redirect> {
    auth::logout(&session);
    session.invalidate()?;
    routes::redirect("admin.session.create")
}

/// `redirect()->intended(route('admin.dashboard.index'))`.
fn intended(session: &Session) -> laravel::Result<Redirect> {
    match session.pull::<String>("url.intended") {
        Some(url) => Ok(Redirect::to(url)),
        None => routes::redirect("admin.dashboard.index"),
    }
}

/// An admin without the dashboard permission lands on the first page their role grants.
fn redirect_to_first_accessible_route(admin: Option<&Admin>, session: &Session) -> laravel::Result<Redirect> {
    let permissions = admin
        .and_then(|admin| admin.role.try_loaded())
        .map(|role| role.permission_keys())
        .unwrap_or_default();

    for permission in &permissions {
        if !auth::has_permission(admin, permission) {
            continue;
        }

        let Some(item) = acl::item(permission) else {
            continue;
        };

        if let Some(route) = navigable_route(admin, item) {
            return routes::redirect(route);
        }

        if let Some(child) = first_accessible_child(admin, &item.key)
            && let Some(route) = navigable_route(admin, child)
        {
            return routes::redirect(route);
        }
    }

    intended(session)
}

/// The first of the item's routes that answers `GET`, needs no parameter, and whose own
/// permission the admin holds.
fn navigable_route<'a>(admin: Option<&Admin>, item: &'a acl::AclItem) -> Option<&'a str> {
    let guards = acl::roles();

    item.route.iter().map(String::as_str).find(|name| {
        let Some((methods, uri)) = routes::methods_and_uri(name) else {
            return false;
        };
        if !methods.split('|').any(|method| method == "GET") {
            return false;
        }
        if guards
            .get(*name)
            .is_some_and(|permission| !auth::has_permission(admin, permission))
        {
            return false;
        }
        !has_required_parameter(uri)
    })
}

fn has_required_parameter(uri: &str) -> bool {
    uri.split('{')
        .skip(1)
        .any(|rest| rest.split('}').next().is_some_and(|name| !name.ends_with('?')))
}

fn first_accessible_child(admin: Option<&Admin>, parent: &str) -> Option<&'static acl::AclItem> {
    let depth = parent.matches('.').count() + 1;
    let prefix = format!("{parent}.");

    let children = acl::items().iter().filter(|item| {
        item.key.starts_with(&prefix)
            && item.key.matches('.').count() == depth
            && auth::has_permission(admin, &item.key)
    });

    for child in children {
        if has_all_required_permissions_for_route(admin, &child.route) {
            return Some(child);
        }
        if let Some(descendant) = first_accessible_child(admin, &child.key) {
            return Some(descendant);
        }
    }

    None
}

/// Every ACL item guarding exactly these routes is granted.
fn has_all_required_permissions_for_route(admin: Option<&Admin>, routes: &[String]) -> bool {
    acl::items()
        .iter()
        .filter(|item| item.route == routes)
        .all(|item| auth::has_permission(admin, &item.key))
}
