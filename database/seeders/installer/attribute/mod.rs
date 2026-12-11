//! Attributes, their options, the default family, and its groups (`Attribute\DatabaseSeeder`).

mod attribute_families;
mod attribute_groups;
mod attribute_options;
mod attributes;

use super::InstallParameters;

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    attributes::seed(params).await?;
    attribute_options::seed(params).await?;
    attribute_families::seed(params).await?;
    attribute_groups::seed(params).await?;

    Ok(())
}
