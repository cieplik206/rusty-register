//! Port of `Webkul\Installer\Http\Middleware\CanInstall`, which Bagisto appends to the global
//! middleware: an installed store keeps every request away from the web installer, and a store
//! not yet installed sends every request to it.

use laravel::config::app::Environment;
use laravel::event::Event;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::json;

use crate::support::{php, routes, translator};

/// Bagisto's `bagisto.installed`: the store was found installed for the first time.
///
/// Bagisto's `Webkul\Installer\Listeners\Installer` answers it by posting the admin's name and
/// email to `updates.bagisto.com`; that tracker is not ported.
#[derive(Event, Debug, Clone)]
pub struct BagistoInstalled;

/// `CanInstall::handle`.
#[middleware]
pub async fn can_install(request: Request, next: Next) -> laravel::Result<Response> {
    if is_public_file(&request) {
        return Ok(next.run(request).await);
    }

    let is_installer_request = is_installer_request(&request);

    if is_already_installed().await? {
        if is_installer_request {
            if !request.ajax() {
                return Ok(routes::redirect("shop.home.index")?.into_response());
            }

            let body = json!({
                "message": translator::trans("installer::app.installer.middleware.already-installed", &[]),
            });

            return Ok((StatusCode::FORBIDDEN, Json(body)).into_response());
        }
    } else if !is_installer_request {
        return Ok(routes::redirect("installer.index")?.into_response());
    }

    Ok(next.run(request).await)
}

/// `Webkul\Installer\Http\Middleware\Locale`: the installer speaks the locale the `locale` query
/// parameter picks, remembered in the session, or else the application's.
///
/// The application locale is `config('app.locale')` as Bagisto reads it on every request: the
/// `.env`'s `APP_LOCALE`, which the installer itself rewrites.
#[middleware]
pub async fn installer_locale(session: Session, request: Request, next: Next) -> laravel::Result<Response> {
    let query = request
        .full_url()
        .split_once('?')
        .map(|(_, query)| routes::parse_query(query))
        .unwrap_or_default();

    let locale_code = query
        .get("locale")
        .map(|locale| crate::installer::environment_manager::php_string(Some(locale)))
        .filter(|locale| !locale.is_empty() && locale != "0");

    if let Some(locale_code) = locale_code {
        translator::set_locale(locale_code.clone());

        session.put("installer_locale", locale_code);
    } else {
        let locale = session.get::<String>("installer_locale").unwrap_or_else(|| {
            crate::installer::environment_manager::get_env_variable("APP_LOCALE", None)
                .unwrap_or_else(translator::default_locale)
        });

        translator::set_locale(locale);
    }

    Ok(next.run(request).await)
}

/// `CanInstall::isAlreadyInstalled()`: the `storage/installed` marker, written (and
/// `bagisto.installed` dispatched) the first time the database shows an installed store.
pub async fn is_already_installed() -> laravel::Result<bool> {
    let marker = laravel::config().app.storage_path("installed");

    if marker.exists() {
        return Ok(true);
    }

    if is_installed().await {
        tokio::fs::write(&marker, "").await?;

        BagistoInstalled.dispatch().await?;

        return Ok(true);
    }

    Ok(false)
}

/// `DatabaseManager::isInstalled()`: the environment is configured, and the database it points at
/// has an `admins` table with at least one admin.
pub async fn is_installed() -> bool {
    if !is_configured(environment_file_path().exists(), std::env::var_os("APP_KEY")) {
        return false;
    }

    let Ok(connection) = laravel::db::default_connection() else {
        return false;
    };

    if !connection.schema().has_table("admins").await.unwrap_or(false) {
        return false;
    }

    laravel::db::table("admins").count().await.is_ok_and(|count| count > 0)
}

/// Bagisto takes a missing `.env` for a fresh copy. A host such as Laravel Cloud configures the
/// application through process environment variables and writes no `.env`, so an application key
/// set there counts as configured too.
fn is_configured(has_environment_file: bool, app_key: Option<std::ffi::OsString>) -> bool {
    has_environment_file || app_key.is_some_and(|key| !key.is_empty())
}

/// `base_path('.env')`, as the framework reads it: under `APP_ENV=testing` the application is
/// configured from `.env.testing` when that file exists.
fn environment_file_path() -> std::path::PathBuf {
    let app = &laravel::config().app;

    let testing = app.base_path.join(".env.testing");

    if app.env == Environment::Testing && testing.exists() {
        return testing;
    }

    app.base_path.join(".env")
}

/// A file under `public/`, such as the installer's own stylesheet: Bagisto's web server answers it
/// before the application, and so before `CanInstall`, runs.
fn is_public_file(request: &Request) -> bool {
    let path = php::rawurldecode(request.path());
    let path = path.trim_start_matches('/');

    if path.is_empty() || path.split('/').any(|segment| segment == "..") {
        return false;
    }

    laravel::config().app.public_path(path).is_file()
}

/// `CanInstall::isInstallerRequest($request)`: the decoded path is `install` or under it.
fn is_installer_request(request: &Request) -> bool {
    let path = php::rawurldecode(request.path());
    let path = path.trim_matches('/');

    path == "install" || path.starts_with("install/")
}

#[cfg(test)]
mod tests {
    use super::is_configured;

    #[test]
    fn an_environment_file_or_an_application_key_configures_the_application() {
        assert!(is_configured(true, None));
        assert!(is_configured(false, Some("base64:key".into())));
        assert!(!is_configured(false, Some("".into())));
        assert!(!is_configured(false, None));
    }
}
