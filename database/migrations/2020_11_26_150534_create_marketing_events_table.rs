// Ported from packages/Webkul/Marketing/src/Database/Migrations/2020_11_26_150534_create_marketing_events_table.php
use laravel::db::{self, Transaction, values};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("marketing_events", |table| {
            table.increments("id");
            table.string("name");
            table.text("description").nullable();
            table.date("date").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    db::table("marketing_events")
        .insert(values! { name: "Birthday", description: "Birthday" })
        .await?;

    Ok(())
}
