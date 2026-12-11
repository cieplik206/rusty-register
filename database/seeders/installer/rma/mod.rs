//! Return reasons, statuses, and rules (`RMA\DatabaseSeeder`).

mod reasons;
mod rules;
mod statuses;

pub async fn seed() -> laravel::Result<()> {
    reasons::seed().await?;
    statuses::seed().await?;
    rules::seed().await?;

    Ok(())
}
