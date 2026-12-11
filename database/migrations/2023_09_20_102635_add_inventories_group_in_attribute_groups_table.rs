// Ported from packages/Webkul/Attribute/src/Database/Migrations/2023_09_20_102635_add_inventories_group_in_attribute_groups_table.php
use laravel::db::{self, Transaction, col, values};

pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let now = laravel::now().timestamp();

    let manage_stock = db::table("attributes")
        .insert_get_id(
            values! {
                code: "manage_stock",
                admin_name: "Manage Stock",
                "type": "boolean",
                position: 1,
                value_per_channel: true,
                default_value: 1,
                is_user_defined: false,
                created_at: now,
                updated_at: now,
            },
            "id",
        )
        .await?;

    let families: Vec<i64> = db::table("attribute_families").pluck("id").await?;

    for family in families {
        db::table("attribute_groups")
            .insert(values! {
                name: "Inventories",
                column: 2,
                is_user_defined: false,
                position: 4,
                attribute_family_id: family,
            })
            .await?;

        let group: i64 = db::table("attribute_groups")
            .filter(col("name").eq("Inventories"))
            .filter(col("attribute_family_id").eq(family))
            .value("id")
            .await?
            .unwrap_or_default();

        db::table("attribute_group_mappings")
            .insert(values! { attribute_group_id: group, attribute_id: manage_stock, position: 1 })
            .await?;
    }

    Ok(())
}
