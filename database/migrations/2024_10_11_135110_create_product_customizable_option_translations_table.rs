// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2024_10_11_135110_create_product_customizable_option_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_customizable_option_translations", |table| {
            table.increments("id");
            table.string("locale");
            table.text("label").nullable();
            table.integer("product_customizable_option_id").unsigned();
            table.unique(["product_customizable_option_id", "locale"]).name("product_customizable_option_id_locale_unique");
            table.foreign(["product_customizable_option_id"]).references("product_customizable_options", ["id"]).name("pcot_product_customizable_option_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
