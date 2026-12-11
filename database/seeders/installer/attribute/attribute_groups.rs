//! `AttributeGroupTableSeeder`: the default family's groups and the attributes in each.

use laravel::db::{self, values};

use crate::seeders::installer::{InstallParameters, sync_sequences, trans};

/// Group id, code, translation key, column, and position.
const GROUPS: [(i32, &str, &str, i32, i32); 8] = [
    (1, "general", "general", 1, 1),
    (2, "description", "description", 1, 2),
    (3, "meta_description", "meta-description", 1, 3),
    (4, "price", "price", 2, 1),
    (5, "shipping", "shipping", 2, 2),
    (6, "settings", "settings", 2, 3),
    (7, "inventories", "inventories", 2, 4),
    (8, "rma", "rma", 2, 5),
];

/// The attribute ids of each group, in position order.
const MAPPINGS: [(i32, &[i32]); 8] = [
    (1, &[1, 27, 2, 3, 4, 23, 24, 25]),
    (2, &[9, 10]),
    (4, &[11, 12, 13, 14, 15]),
    (3, &[16, 17, 18]),
    (5, &[19, 20, 21, 22]),
    (6, &[5, 6, 7, 8, 26]),
    (7, &[28]),
    (8, &[29, 30]),
];

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("attribute_groups").delete().await?;
    db::table("attribute_group_mappings").delete().await?;

    let groups: Vec<_> = GROUPS
        .iter()
        .map(|&(id, code, name, column, position)| {
            values! {
                id: id,
                code: code,
                name: trans(&format!("attribute.attribute-groups.{name}"), &params.default_locale),
                column: column,
                is_user_defined: false,
                position: position,
                attribute_family_id: 1,
            }
        })
        .collect();

    db::table("attribute_groups").insert(groups).await?;

    let mappings: Vec<_> = MAPPINGS
        .iter()
        .flat_map(|&(group_id, attribute_ids)| {
            attribute_ids.iter().zip(1..).map(move |(&attribute_id, position)| {
                values! {
                    attribute_id: attribute_id,
                    attribute_group_id: group_id,
                    position: position,
                }
            })
        })
        .collect();

    db::table("attribute_group_mappings").insert(mappings).await?;

    sync_sequences(&["attribute_groups"]).await
}
