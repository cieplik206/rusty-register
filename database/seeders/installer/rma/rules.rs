//! `RMARulesSeeder`: the basic return rule.

use laravel::db::{self, values};

pub async fn seed() -> laravel::Result<()> {
    db::table("rma_rules").delete().await?;

    let now = laravel::now();

    db::table("rma_rules")
        .insert(values! {
            name: "Basic",
            description: "1",
            status: true,
            return_period: 10,
            created_at: &now,
            updated_at: &now,
        })
        .await?;

    Ok(())
}
