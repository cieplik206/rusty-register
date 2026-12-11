use laravel::Application;
use laravel::foundation::ApplicationBuilder;

use crate::RustyRegisterServiceProvider;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

/// An application with only the package installed, rooted at the package's directory so the
/// views, translations and assets are read where they're developed. `TEST_DATABASE_URL` points
/// the suite at another database.
pub fn configure() -> ApplicationBuilder {
    let database = std::env::var("TEST_DATABASE_URL").ok();

    Application::configure()
        .with_providers(|providers| {
            providers.add(RustyRegisterServiceProvider);
        })
        .with_seeders(|seeders, _| {
            seeders.discover(env!("CARGO_CRATE_NAME"));
        })
        .with_routing(|routing, _| {
            routing.channels(crate::channels).health("/up");
        })
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(database.iter().map(|url| ("DATABASE_URL", url.as_str())))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
        .seed_once(crate::seeders::bagisto)
}
