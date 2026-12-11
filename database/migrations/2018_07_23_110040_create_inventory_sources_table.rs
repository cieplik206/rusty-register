// Ported from packages/Webkul/Inventory/src/Providers/../Database/Migrations/2018_07_23_110040_create_inventory_sources_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("inventory_sources", |table| {
            table.increments("id");
            table.string("code");
            table.unique("code");
            table.string("name");
            table.text("description").nullable();
            table.string("contact_name");
            table.string("contact_email");
            table.string("contact_number");
            table.string("contact_fax").nullable();
            table.string("country");
            table.string("state");
            table.string("city");
            table.string("street");
            table.string("postcode");
            table.integer("priority").default("0");
            table.decimal("latitude", 10, 5).nullable();
            table.decimal("longitude", 10, 5).nullable();
            table.boolean("status").default(true);
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
