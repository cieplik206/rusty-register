use laravel::console::{Console, command};
use laravel::db;

use crate::seeders::installer::product;
use crate::seeders::{InstallParameters, install};

/// Seed a freshly migrated database like `bagisto:install`, with the given locales and currencies.
#[command("bagisto:seed")]
async fn install_seed(
    /// The default locale.
    #[arg(long, default_value = "en")]
    locale: String,
    /// The locales the channel allows, separated by commas (default: only the default locale).
    #[arg(long, value_delimiter = ',')]
    locales: Vec<String>,
    /// The default currency.
    #[arg(long, default_value = "USD")]
    currency: String,
    /// The currencies the channel allows, separated by commas (default: only the default currency).
    #[arg(long, value_delimiter = ',')]
    currencies: Vec<String>,
    /// Also seed the sample catalogue, as `bagisto:install --demo-samples` does (Bagisto's
    /// `ProductTableSeeder`); run `indexer:index --mode=full` afterwards.
    #[arg(long)]
    demo_samples: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let mut params = InstallParameters::new(&locale, &currency);

    if !locales.is_empty() {
        params.allowed_locales = locales;
    }

    if !currencies.is_empty() {
        params.allowed_currencies = currencies;
    }

    db::transaction(async |_| install(&params).await).await?;

    if demo_samples {
        product::run(&params).await?;

        console.success("Seeded the sample catalogue.");
    }

    console.success(format!(
        "Seeded locales [{}] and currencies [{}].",
        params.allowed_locales.join(", "),
        params.allowed_currencies.join(", ")
    ));

    Ok(())
}
