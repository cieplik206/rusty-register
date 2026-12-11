// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2018_07_27_070011_create_product_attribute_values_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_attribute_values", |table| {
            table.increments("id");
            table.string("locale").nullable();
            table.string("channel").nullable();
            table.text("text_value").nullable();
            table.boolean("boolean_value").nullable();
            table.integer("integer_value").nullable();
            table.decimal("float_value", 12, 4).nullable();
            table.date_time("datetime_value").precision(0).nullable();
            table.date("date_value").nullable();
            table.jsonb("json_value").nullable();
            table.integer("product_id").unsigned();
            table.integer("attribute_id").unsigned();
            table.unique(["channel", "locale", "attribute_id", "product_id"]).name("chanel_locale_attribute_value_index_unique");
            table.foreign(["product_id"]).references("products", ["id"]).name("product_attribute_values_product_id_foreign").cascade_on_delete();
            table.foreign(["attribute_id"]).references("attributes", ["id"]).name("product_attribute_values_attribute_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
