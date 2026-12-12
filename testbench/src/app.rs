use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use rusty_register::RustyRegisterServiceProvider;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(RustyRegisterServiceProvider);
            #[cfg(feature = "test-payments")]
            providers.add(test_payments::TestPaymentsServiceProvider);
            #[cfg(feature = "addons")]
            {
                providers.add(acme_pay::AcmePayServiceProvider);
                providers.add(acme_notes::AcmeNotesServiceProvider);
                providers.add(acceptance_seed::AcceptanceSeedServiceProvider);
            }
        })
        .with_seeders(|seeders, _| {
            seeders.discover("rusty_register");
        })
        .with_routing(|routing, _| {
            routing.channels(rusty_register::channels).health("/up");
        })
}

pub fn create() -> Application {
    configure().create()
}
