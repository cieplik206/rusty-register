//! Locales, currencies, countries, states, the default channel, and configuration (`Core\DatabaseSeeder`).

mod channels;
mod config;
mod countries;
mod currencies;
mod locales;
mod states;

use super::InstallParameters;

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    locales::seed(params).await?;
    currencies::seed(params).await?;
    countries::seed().await?;
    states::seed().await?;
    channels::seed(params).await?;
    config::seed().await?;

    Ok(())
}
