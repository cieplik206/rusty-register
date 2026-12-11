// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2018_07_05_130148_create_attributes_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("attributes", |table| {
            table.increments("id");
            table.string("code");
            table.unique("code");
            table.string("admin_name");
            table.string("type");
            table.string("swatch_type").nullable();
            table.string("validation").nullable();
            table.integer("position").nullable();
            table.boolean("is_required").default(false);
            table.boolean("is_unique").default(false);
            table.boolean("is_filterable").default(false);
            table.boolean("is_comparable").default(false);
            table.boolean("is_configurable").default(false);
            table.boolean("is_user_defined").default(true);
            table.boolean("is_visible_on_front").default(false);
            table.boolean("value_per_locale").default(false);
            table.boolean("value_per_channel").default(false);
            table.boolean("enable_wysiwyg").default(false);
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
