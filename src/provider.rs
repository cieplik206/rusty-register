use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::cookie::EncryptCookies;
use laravel::foundation::ServiceProvider;
use laravel::http::middleware::{ConvertEmptyStringsToNull, SecurityHeaders};
use laravel_pdf::PdfServiceProvider;

use crate::config::bagisto::Bagisto;
use crate::routes;
use crate::support::core::core_context;
use crate::support::smtp::{self, SmtpSettings, SmtpTransport};

laravel::db::migrations!(fn migrations = "database/migrations");

/// Registers the storefront, the admin panel, their migrations, commands, listeners and
/// middleware in an application.
///
/// ```no_run
/// use laravel::Application;
///
/// let application = Application::configure()
///     .with_providers(|providers| {
///         providers.add(rusty_register::RustyRegisterServiceProvider);
///     })
///     .with_seeders(|seeders, _| {
///         seeders.discover("rusty_register");
///     });
/// # let _ = application;
/// ```
pub struct RustyRegisterServiceProvider;

impl ServiceProvider for RustyRegisterServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        ServiceProvider::config(&spatie_medialibrary::service_provider(), config, env);
        PdfServiceProvider.config(config, env);
        config.discover(env!("CARGO_CRATE_NAME"), env);

        smtp::configure(&mut config.mail, env);
        config.set(crate::support::core::config::Overrides::default());
        config.set(crate::support::exceptions::Recorder::default());
        config.set(crate::image_cache::State::default());
        config.set(crate::support::theme::Themes::default());
        config.set(crate::support::storage::RemoteDisk::default());
        config.set(crate::support::maintenance::Maintenance::default());
        config.set(crate::payment::gateways::Gateways::default());
        config.set(crate::sales::outbox::Receivers::default());
        config.set(crate::sales::reservations::Authorities::default());
        config.set(crate::admin_ui::sections::Sections::default());
        config.set(crate::admin_ui::pages::Pages::default());
        config.set(crate::admin_ui::frontend::Frontends::default());
    }

    fn register(&self, app: &mut Registrar) {
        ServiceProvider::register(&spatie_medialibrary::service_provider(), app);
        PdfServiceProvider.register(app);
        app.discover(env!("CARGO_CRATE_NAME"));
        crate::admin_ui::admin_routes(app, |routes| {
            routes.get("/extensions/{key}", crate::admin_ui::pages::show);
        });
        app.migrations().add(migrations());
        crate::blog::register(app);

        app.mail().extend(smtp::DRIVER, async |_app, mailer| {
            Ok(SmtpTransport {
                settings: mailer.settings::<SmtpSettings>()?.clone(),
            })
        });

        let admin_url = app.config().section::<Bagisto>().admin_url.clone();
        // The panel dictionary must pass global HTTP authentication without consuming
        // session flash data or changing the previous URL.
        let bootstrap = format!("/{}/panel/bootstrap/{{file}}", admin_url.trim_matches('/'));
        app.routing()
            .routes(move |route| {
                route.get(&bootstrap, crate::admin_ui::bootstrap);
            })
            .web(move |route| routes::web::routes(route, &admin_url))
            .api(routes::api::routes);

        let errors = app.errors();
        errors.respond(crate::support::core::exceptions::respond);
        errors.report_all(crate::support::exceptions::record);

        app.views().minijinja(crate::support::views::configure);

        let middleware = app.middleware();
        // Bagisto keeps empty strings, encrypts every cookie but the two its scripts read and
        // trusts every proxy. Every POST is CSRF-checked: a payment package exempts its own
        // provider callbacks route by route (`without_middleware::<PreventRequestForgery>()`).
        middleware.remove::<ConvertEmptyStringsToNull>();
        middleware.replace(EncryptCookies::except(["sidebar_collapsed", "dark_mode"]));
        middleware.trust_proxies(["*"]);
        middleware.prepend(crate::http::middleware::json_method::json_method);
        middleware.append(crate::http::middleware::installer::can_install);
        middleware.append(crate::image_cache::controller::serve);
        // Bagisto sets its own security headers, which let the appearance preview be framed.
        middleware.remove::<SecurityHeaders>();
        middleware.prepend(crate::http::middleware::secure_headers::secure_headers);
        middleware.web(|web| {
            web.append(core_context);
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        ServiceProvider::boot(&spatie_medialibrary::service_provider(), app).await?;
        PdfServiceProvider.boot(app).await?;

        crate::image_cache::boot();
        crate::social_login::boot();
        crate::social_share::boot();

        Ok(())
    }
}
