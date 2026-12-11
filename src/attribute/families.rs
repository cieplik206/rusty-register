//! Port of `packages/Webkul/Attribute/src/Repositories/AttributeFamilyRepository.php` and
//! `AttributeGroupRepository.php`.

use laravel::db::{self, Values, col};
use serde_json::{Value, json};

use super::attributes::{find_by_code, php_items};
use crate::models::attribute::{Attribute, AttributeFamily, AttributeGroup};
use crate::support::core::config::display;
use crate::support::core::repositories::fill;

/// `AttributeFamily::$fillable`.
const FAMILY_FILLABLE: [&str; 2] = ["code", "name"];

/// `AttributeGroup::$fillable`.
const GROUP_FILLABLE: [&str; 5] = ["code", "name", "column", "position", "is_user_defined"];

/// Port of `AttributeFamilyRepository::create`: the family, its groups and the attributes of each
/// group, in the order given.
pub async fn create(data: Value) -> laravel::Result<AttributeFamily> {
    let id = db::table("attribute_families")
        .insert_get_id(
            fill::fillable_row("attribute_families", &data, &FAMILY_FILLABLE).await?,
            "id",
        )
        .await?;
    let family_id = u32::try_from(id).unwrap_or_default();

    for (_, group) in php_items(&data["attribute_groups"]) {
        let group_id = create_group(family_id, group).await?;

        for (key, attribute) in php_items(&group["custom_attributes"]) {
            let attribute = match attribute.get("id").filter(|id| !id.is_null()) {
                Some(id) => {
                    Attribute::find(
                        fill::integer(id)
                            .and_then(|id| u32::try_from(id).ok())
                            .unwrap_or_default(),
                    )
                    .await?
                }
                None => find_by_code(&display(&attribute["code"])).await?,
            };

            let Some(attribute) = attribute else {
                continue;
            };

            let position = key.parse::<usize>().unwrap_or_default() + 1;
            attach(group_id, attribute.id, &json!(position)).await?;
        }
    }

    AttributeFamily::find_or_fail(family_id).await
}

/// Port of `AttributeFamilyRepository::update`: the family's name and groups; new groups
/// (`group_*` keys) are created, the others updated with their attributes, and the groups the data
/// leaves out deleted.
pub async fn update(data: Value, id: u32) -> laravel::Result<AttributeFamily> {
    AttributeFamily::find_or_fail(id).await?;

    if fill::fills_any(&data, &FAMILY_FILLABLE) {
        db::table("attribute_families")
            .filter(col("id").eq(id))
            .update(fill::fillable_row("attribute_families", &data, &FAMILY_FILLABLE).await?)
            .await?;
    }

    let mut previous_group_ids: Vec<u32> = db::table("attribute_groups")
        .filter(col("attribute_family_id").eq(id))
        .order_by("id")
        .pluck("id")
        .await?;

    for (group_key, group_inputs) in php_items(&data["attribute_groups"]) {
        if group_key.contains("group_") {
            let group_id = create_group(id, group_inputs).await?;

            for (_, attribute_inputs) in php_items(&group_inputs["custom_attributes"]) {
                attach(group_id, attribute_id(attribute_inputs), &attribute_inputs["position"]).await?;
            }

            continue;
        }

        let group_id = group_key.parse::<u32>().unwrap_or_default();
        previous_group_ids.retain(|previous| *previous != group_id);

        update_group(group_inputs, group_id).await?;

        let mut previous_attribute_ids: Vec<u32> = db::table("attribute_group_mappings")
            .filter(col("attribute_group_id").eq(group_id))
            .order_by("position")
            .pluck("attribute_id")
            .await?;

        for (_, attribute_inputs) in php_items(&group_inputs["custom_attributes"]) {
            let attribute_id = attribute_id(attribute_inputs);

            if let Some(index) = previous_attribute_ids
                .iter()
                .position(|previous| *previous == attribute_id)
            {
                previous_attribute_ids.remove(index);

                db::table("attribute_group_mappings")
                    .filter(col("attribute_group_id").eq(group_id))
                    .filter(col("attribute_id").eq(attribute_id))
                    .update(fill::set(Values::new(), "position", &attribute_inputs["position"]))
                    .await?;
            } else {
                attach(group_id, attribute_id, &attribute_inputs["position"]).await?;
            }
        }

        if !previous_attribute_ids.is_empty() {
            db::table("attribute_group_mappings")
                .filter(col("attribute_group_id").eq(group_id))
                .filter(col("attribute_id").is_in(previous_attribute_ids.as_slice()))
                .delete()
                .await?;
        }
    }

    for group_id in previous_group_ids {
        AttributeGroup::find_or_fail(group_id).await?.delete().await?;
    }

    AttributeFamily::find_or_fail(id).await
}

/// Port of `AttributeFamilyRepository::delete`: the family, with its groups.
pub async fn delete(id: u32) -> laravel::Result<()> {
    AttributeFamily::find_or_fail(id).await?.delete().await
}

/// `$family->attribute_groups()->create($group)`.
async fn create_group(family_id: u32, group: &Value) -> laravel::Result<u32> {
    let id = db::table("attribute_groups")
        .insert_get_id(
            fill::fillable_row("attribute_groups", group, &GROUP_FILLABLE)
                .await?
                .set("attribute_family_id", family_id),
            "id",
        )
        .await?;

    Ok(u32::try_from(id).unwrap_or_default())
}

/// `AttributeGroupRepository::update($inputs, $id)`.
async fn update_group(group: &Value, id: u32) -> laravel::Result<()> {
    AttributeGroup::find_or_fail(id).await?;

    if fill::fills_any(group, &GROUP_FILLABLE) {
        db::table("attribute_groups")
            .filter(col("id").eq(id))
            .update(fill::fillable_row("attribute_groups", group, &GROUP_FILLABLE).await?)
            .await?;
    }

    Ok(())
}

/// `$attributeGroup->custom_attributes()->save($attribute, ['position' => $position])`.
async fn attach(group_id: u32, attribute_id: u32, position: &Value) -> laravel::Result<()> {
    Attribute::find_or_fail(attribute_id).await?;

    db::table("attribute_group_mappings")
        .insert(fill::set(
            Values::new()
                .set("attribute_group_id", group_id)
                .set("attribute_id", attribute_id),
            "position",
            position,
        ))
        .await?;

    Ok(())
}

/// The `id` of a group's attribute inputs.
fn attribute_id(inputs: &Value) -> u32 {
    fill::integer(&inputs["id"])
        .and_then(|id| u32::try_from(id).ok())
        .unwrap_or_default()
}
