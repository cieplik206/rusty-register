// Ported from packages/Webkul/SocialLogin/src/Providers/../Database/Migrations/2020_06_25_162154_create_customer_social_accounts_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customer_social_accounts", |table| {
            table.increments("id");
            table.integer("customer_id").unsigned();
            table.string("provider_name").nullable();
            table.string("provider_id").nullable();
            table.unique("provider_id");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("customer_social_accounts_customer_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
