// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2018_07_05_135152_create_attribute_groups_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("attribute_groups", |table| {
            table.increments("id");
            table.integer("attribute_family_id").unsigned();
            table.string("name");
            table.integer("position").default("0");
            table.boolean("is_user_defined").default(true);
            table.unique(["attribute_family_id", "name"]).name("attribute_groups_attribute_family_id_name_unique");
            table.foreign(["attribute_family_id"]).references("attribute_families", ["id"]).name("attribute_groups_attribute_family_id_foreign").cascade_on_delete();
        })
        .await?;

    tx.schema()
        .create("attribute_group_mappings", |table| {
            table.integer("attribute_id").unsigned();
            table.integer("attribute_group_id").unsigned();
            table.integer("position").nullable();
            table.primary(["attribute_id", "attribute_group_id"]).name("attribute_group_mappings_attribute_id_attribute_group_id_primary");
            table.foreign(["attribute_id"]).references("attributes", ["id"]).name("attribute_group_mappings_attribute_id_foreign").cascade_on_delete();
            table.foreign(["attribute_group_id"]).references("attribute_groups", ["id"]).name("attribute_group_mappings_attribute_group_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
