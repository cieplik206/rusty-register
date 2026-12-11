// Ported from packages/Webkul/GDPR/src/Providers/../Database/Migrations/2020_08_07_174804_create_gdpr_data_request_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("gdpr_data_request", |table| {
            table.increments("id");
            table.integer("customer_id").unsigned();
            table.string("email");
            table.string("status");
            table.string("type");
            table.string("message").length(500);
            table.timestamp("revoked_at").precision(0).nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("gdpr_data_request_customer_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
