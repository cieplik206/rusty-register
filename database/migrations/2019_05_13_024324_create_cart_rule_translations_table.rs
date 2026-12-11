// Ported from packages/Webkul/CartRule/src/Providers/../Database/Migrations/2019_05_13_024324_create_cart_rule_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_rule_translations", |table| {
            table.increments("id");
            table.string("locale");
            table.text("label").nullable();
            table.integer("cart_rule_id").unsigned();
            table.unique(["cart_rule_id", "locale"]).name("cart_rule_translations_cart_rule_id_locale_unique");
            table.foreign(["cart_rule_id"]).references("cart_rules", ["id"]).name("cart_rule_translations_cart_rule_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
