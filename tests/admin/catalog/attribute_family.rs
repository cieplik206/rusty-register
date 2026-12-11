//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/AttributeFamilyTest.php`.

use app::events::{
    AttributeFamilyCreated, AttributeFamilyCreating, AttributeFamilyDeleted, AttributeFamilyDeleting,
    AttributeFamilyUpdated, AttributeFamilyUpdating,
};
use app::models::attribute::{Attribute, AttributeFamily, AttributeGroup};
use app::models::product::Product;
use app::support::translator::trans;
use laravel::db::{self, col};
use laravel::event;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::{Map, Value};

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `$family->attribute_groups`: the family's groups, ordered by column and position.
async fn attribute_groups(family_id: u32) -> laravel::Result<Vec<AttributeGroup>> {
    AttributeGroup::query()
        .filter(AttributeGroup::attribute_family_id.eq(family_id))
        .order_by(AttributeGroup::column)
        .order_by(AttributeGroup::position)
        .get()
        .await
}

/// `$family->attribute_groups()->count()`.
async fn attribute_group_count(family_id: u32) -> laravel::Result<u64> {
    AttributeGroup::query()
        .filter(AttributeGroup::attribute_family_id.eq(family_id))
        .count()
        .await
}

/// `$group->custom_attributes`: the id and code of each attribute of the group, ordered by their
/// position in the group.
async fn custom_attributes(group_id: u32) -> laravel::Result<Vec<(u32, String)>> {
    db::table("attributes")
        .join(
            "attribute_group_mappings",
            col("attribute_group_mappings.attribute_id").eq(col("attributes.id")),
        )
        .filter(col("attribute_group_mappings.attribute_group_id").eq(group_id))
        .order_by("attribute_group_mappings.position")
        .select(["attributes.id", "attributes.code"])
        .get::<(u32, String)>()
        .await
}

/// `buildGroupsPayloadFromFamily($family)`: the attribute groups payload of a family, keyed by
/// group id as the editor sends it.
async fn build_groups_payload_from_family(family_id: u32) -> laravel::Result<Map<String, Value>> {
    let mut payload = Map::new();

    for group in attribute_groups(family_id).await? {
        let attributes: Vec<Value> = custom_attributes(group.id)
            .await?
            .into_iter()
            .enumerate()
            .map(|(index, (id, _))| json!({ "id": id.to_string(), "position": (index + 1).to_string() }))
            .collect();

        payload.insert(
            group.id.to_string(),
            json!({
                "code": group.code,
                "name": group.name,
                "position": group.position.to_string(),
                "column": group.column.to_string(),
                "is_user_defined": group.is_user_defined,
                "custom_attributes": attributes,
            }),
        );
    }

    Ok(payload)
}

/// `AttributeFamily::query()->where('code', 'default')->first()`.
async fn default_family() -> laravel::Result<AttributeFamily> {
    AttributeFamily::query()
        .filter(AttributeFamily::code.eq(AttributeFamily::DEFAULT_CODE))
        .first_or_fail()
        .await
}

/// `buildDefaultFamilyPayload($code, $name)`: a full store/update payload using the default family
/// as template.
async fn build_default_family_payload(code: &str, name: &str) -> laravel::Result<Value> {
    let groups = build_groups_payload_from_family(default_family().await?.id).await?;

    Ok(json!({
        "code": code,
        "name": name,
        "attribute_groups": groups,
    }))
}

/// `fake()->unique()->lexify('family_??????????')`: ten random lowercase letters, which do not
/// repeat in practice.
fn unique_family_code() -> String {
    fake(|fake| {
        let suffix: String = (0..10).map(|_| char::from(b'a' + fake.number(0..26_u8))).collect();
        format!("family_{suffix}")
    })
}

/// `AttributeFamily::with('attribute_groups')->where('code', $code)->first()`.
async fn family_by_code(code: &str) -> laravel::Result<Option<AttributeFamily>> {
    AttributeFamily::query()
        .filter(AttributeFamily::code.eq(code))
        .first()
        .await
}

// Index

#[laravel::test]
async fn should_return_the_attribute_family_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.catalog.families.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.families.index.title", &[]));
    assert_see_text(&response, &trans("admin::app.catalog.families.index.add", &[]));
    Ok(())
}

#[laravel::test]
async fn should_return_attribute_family_listing_via_datagrid(app: Application) -> laravel::Result<()> {
    let family = AttributeFamily::factory().create().await?;

    let admin = login_as_admin().await?;

    app.get(route("admin.catalog.families.index"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .header("x-requested-with", "XMLHttpRequest")
        .await
        .assert_ok()
        .assert_json_path("records.0.id", family.id)
        .assert_json_path("records.0.code", &family.code);
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_attribute_family_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.catalog.families.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_attribute_family_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.catalog.families.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.families.create.title", &[]));
    assert_see_text(&response, &trans("admin::app.catalog.families.create.back-btn", &[]));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_new_attribute_family_with_all_default_groups_and_attributes(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = unique_family_code();
    let payload = build_default_family_payload(&code, "Test Family").await?;

    app.post(route("admin.catalog.families.store"))
        .with_session(admin_session(&admin))
        .json(payload)
        .await
        .assert_redirect_to(route("admin.catalog.families.index"));

    let family = family_by_code(&code).await?;

    assert!(family.is_some());
    let family = family.unwrap();
    assert_eq!(family.name, "Test Family");

    let groups = attribute_groups(family.id).await?;
    assert_eq!(groups.len(), 8);

    let general = groups.iter().find(|group| group.code.as_deref() == Some("general"));

    assert!(general.is_some());
    let codes: Vec<String> = custom_attributes(general.unwrap().id)
        .await?
        .into_iter()
        .map(|(_, code)| code)
        .collect();
    assert!(codes.contains(&"sku".to_owned()));
    assert!(codes.contains(&"name".to_owned()));
    Ok(())
}

#[laravel::test]
async fn should_store_a_family_with_groups_in_both_columns(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = unique_family_code();
    let payload = build_default_family_payload(&code, "Two-Column Family").await?;

    app.post(route("admin.catalog.families.store"))
        .with_session(admin_session(&admin))
        .json(payload)
        .await
        .assert_redirect_to(route("admin.catalog.families.index"));

    let family = family_by_code(&code).await?.expect("the family was stored");
    let mut columns: Vec<i32> = attribute_groups(family.id)
        .await?
        .into_iter()
        .map(|group| group.column)
        .collect();
    columns.sort();
    columns.dedup();

    assert_eq!(columns, vec![1, 2]);
    Ok(())
}

#[laravel::test]
async fn should_store_a_family_with_all_default_groups_plus_an_extra_custom_group(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = unique_family_code();
    let mut payload = build_default_family_payload(&code, "Extended Family").await?;

    let custom_attribute = create!(Attribute::factory() { r#type: "text" }).await?;

    payload["attribute_groups"]["group_1_0"] = json!({
        "code": "custom_info",
        "name": "Custom Info",
        "position": "99",
        "column": "2",
        "is_user_defined": 1,
        "custom_attributes": [
            { "id": custom_attribute.id.to_string(), "position": "1" },
        ],
    });

    app.post(route("admin.catalog.families.store"))
        .with_session(admin_session(&admin))
        .json(payload)
        .await
        .assert_redirect_to(route("admin.catalog.families.index"));

    let family = family_by_code(&code).await?.expect("the family was stored");
    let groups = attribute_groups(family.id).await?;

    assert_eq!(groups.len(), 9);

    let custom_group = groups.iter().find(|group| group.code.as_deref() == Some("custom_info"));

    assert!(custom_group.is_some());
    let attributes = custom_attributes(custom_group.unwrap().id).await?;
    assert_eq!(attributes.len(), 1);
    assert_eq!(attributes[0].0, custom_attribute.id);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.families.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["name"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_code_starts_with_a_number(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.families.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": "123invalid",
            "name": "Invalid Code",
            "attribute_groups": {
                "1": { "code": "general", "name": "General", "column": "1", "position": "1" },
            },
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_code_already_exists_on_store(app: Application) -> laravel::Result<()> {
    let existing = AttributeFamily::factory().create().await?;

    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.families.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": existing.code,
            "name": "Duplicate",
            "attribute_groups": {
                "1": { "code": "general", "name": "General", "column": "1", "position": "1" },
            },
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_attribute_group_column_is_invalid(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.families.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": unique_family_code(),
            "name": "Invalid Column",
            "attribute_groups": {
                "1": { "code": "general", "name": "General", "column": "5", "position": "1" },
            },
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["attribute_groups.1.column"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_attribute_group_name_is_missing(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.families.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": unique_family_code(),
            "name": "Missing Group Name",
            "attribute_groups": {
                "1": { "code": "general", "column": "1", "position": "1" },
            },
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["attribute_groups.1.name"]);
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_storing_a_family(app: Application) -> laravel::Result<()> {
    let events = event::fake();

    let admin = login_as_admin().await?;

    let payload = build_default_family_payload(&unique_family_code(), "Event Family").await?;

    app.post(route("admin.catalog.families.store"))
        .with_session(admin_session(&admin))
        .json(payload)
        .await
        .assert_redirect_to(route("admin.catalog.families.index"));

    events.assert_dispatched::<AttributeFamilyCreating>();
    events.assert_dispatched::<AttributeFamilyCreated>();
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_attribute_family_edit_page_with_all_groups(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let default_family = default_family().await?;

    let response = app
        .get(route_with(
            "admin.catalog.families.edit",
            vec![default_family.id.into()],
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.families.edit.title", &[]));
    assert_see_text(&response, "General");
    assert_see_text(&response, "Price");
    assert_see_text(&response, "Shipping");
    assert_see_text(&response, "Description");
    assert_see_text(&response, "Meta Description");
    assert_see_text(&response, "Settings");
    Ok(())
}

#[laravel::test]
async fn should_return_404_for_a_non_existent_family_edit_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route_with("admin.catalog.families.edit", vec![99999.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_a_family_name_while_preserving_all_groups_and_attributes(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let default_family = default_family().await?;
    let original_group_count = attribute_group_count(default_family.id).await?;

    let payload = build_groups_payload_from_family(default_family.id).await?;

    app.put(route_with(
        "admin.catalog.families.update",
        vec![default_family.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "code": default_family.code,
        "name": "Default Updated",
        "attribute_groups": payload,
    }))
    .await
    .assert_redirect_to(route("admin.catalog.families.index"));

    app.assert_database_has(
        "attribute_families",
        json!({ "id": default_family.id, "name": "Default Updated" }),
    )
    .await;

    assert_eq!(attribute_group_count(default_family.id).await?, original_group_count);
    Ok(())
}

#[laravel::test]
async fn should_add_a_new_group_to_an_existing_family_during_update(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let default_family = default_family().await?;
    let original_group_count = attribute_group_count(default_family.id).await?;

    let mut payload = build_groups_payload_from_family(default_family.id).await?;

    payload.insert(
        "group_1_new".into(),
        json!({
            "code": "custom_section",
            "name": "Custom Section",
            "column": "2",
            "position": "99",
            "is_user_defined": 1,
        }),
    );

    app.put(route_with(
        "admin.catalog.families.update",
        vec![default_family.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "code": default_family.code,
        "name": default_family.name,
        "attribute_groups": payload,
    }))
    .await
    .assert_redirect_to(route("admin.catalog.families.index"));

    assert_eq!(
        attribute_group_count(default_family.id).await?,
        original_group_count + 1
    );

    app.assert_database_has(
        "attribute_groups",
        json!({ "attribute_family_id": default_family.id, "code": "custom_section" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_remove_a_user_defined_group_when_omitted_from_update_payload(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = unique_family_code();
    let mut payload = build_default_family_payload(&code, "Removable Groups").await?;

    payload["attribute_groups"]["group_1_0"] = json!({
        "code": "keep_me", "name": "Keep Me", "column": "1", "position": "90",
        "is_user_defined": 1,
    });
    payload["attribute_groups"]["group_2_0"] = json!({
        "code": "remove_me", "name": "Remove Me", "column": "2", "position": "91",
        "is_user_defined": 1,
    });

    app.post(route("admin.catalog.families.store"))
        .with_session(admin_session(&admin))
        .json(payload)
        .await
        .assert_redirect_to(route("admin.catalog.families.index"));

    let family = family_by_code(&code).await?.expect("the family was stored");
    let groups = attribute_groups(family.id).await?;

    assert_eq!(groups.len(), 10);

    let keep_group = groups
        .iter()
        .find(|group| group.code.as_deref() == Some("keep_me"))
        .expect("the keep_me group was stored");
    let remove_group = groups
        .iter()
        .find(|group| group.code.as_deref() == Some("remove_me"))
        .expect("the remove_me group was stored");

    let mut update_payload = build_groups_payload_from_family(family.id).await?;
    update_payload.remove(&remove_group.id.to_string());

    app.put(route_with("admin.catalog.families.update", vec![family.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": family.code,
            "name": family.name,
            "attribute_groups": update_payload,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.families.index"));

    assert_eq!(attribute_group_count(family.id).await?, 9);

    app.assert_database_missing("attribute_groups", json!({ "id": remove_group.id }))
        .await;
    app.assert_database_has("attribute_groups", json!({ "id": keep_group.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let family = AttributeFamily::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.families.update", vec![family.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["name"]);
    Ok(())
}

#[laravel::test]
async fn should_allow_updating_a_family_with_its_own_code(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let default_family = default_family().await?;
    let payload = build_groups_payload_from_family(default_family.id).await?;

    app.put(route_with(
        "admin.catalog.families.update",
        vec![default_family.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "code": default_family.code,
        "name": default_family.name,
        "attribute_groups": payload,
    }))
    .await
    .assert_redirect_to(route("admin.catalog.families.index"));
    Ok(())
}

#[laravel::test]
async fn should_keep_the_code_of_an_attribute_family_unchanged_on_update(app: Application) -> laravel::Result<()> {
    let family = AttributeFamily::factory().create().await?;

    let default_family = default_family().await?;

    let admin = login_as_admin().await?;

    for attribute_family in [&family, &default_family] {
        app.put(route_with(
            "admin.catalog.families.update",
            vec![attribute_family.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": format!("submitted_code_{}", attribute_family.id),
            "name": attribute_family.name,
            "attribute_groups": build_groups_payload_from_family(attribute_family.id).await?,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.families.index"));

        app.assert_database_has(
            "attribute_families",
            json!({ "id": attribute_family.id, "code": attribute_family.code }),
        )
        .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_code_conflicts_with_another_family_on_update(
    app: Application,
) -> laravel::Result<()> {
    let family_a = AttributeFamily::factory().create().await?;
    let family_b = AttributeFamily::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.families.update", vec![family_b.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": family_a.code,
            "name": "Conflict",
            "attribute_groups": {
                "group_1": {
                    "code": "general", "name": "General", "column": "1", "position": "1",
                    "is_user_defined": 1,
                },
            },
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_updating_a_family(app: Application) -> laravel::Result<()> {
    let events = event::fake();

    let admin = login_as_admin().await?;

    let default_family = default_family().await?;
    let payload = build_groups_payload_from_family(default_family.id).await?;

    app.put(route_with(
        "admin.catalog.families.update",
        vec![default_family.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "code": default_family.code,
        "name": "Updated",
        "attribute_groups": payload,
    }))
    .await
    .assert_redirect_to(route("admin.catalog.families.index"));

    events.assert_dispatched::<AttributeFamilyUpdating>();
    events.assert_dispatched::<AttributeFamilyUpdated>();
    Ok(())
}

// Destroy

#[laravel::test]
async fn should_delete_an_attribute_family(app: Application) -> laravel::Result<()> {
    let family = AttributeFamily::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with("admin.catalog.families.delete", vec![family.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.families.delete-success", &[]));

    app.assert_database_missing("attribute_families", json!({ "id": family.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_not_delete_a_family_that_has_associated_products(app: Application) -> laravel::Result<()> {
    let family = AttributeFamily::factory().create().await?;

    create!(Product::factory() {
        attribute_family_id: family.id,
    })
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with("admin.catalog.families.delete", vec![family.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_bad_request();
    assert_see_text(
        &response,
        &trans("admin::app.catalog.families.attribute-product-error", &[]),
    );

    app.assert_database_has("attribute_families", json!({ "id": family.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_return_404_when_deleting_a_non_existent_family(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.delete(route_with("admin.catalog.families.delete", vec![99999.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_deleting_a_family(app: Application) -> laravel::Result<()> {
    let events = event::fake();

    let family = AttributeFamily::factory().create().await?;

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.catalog.families.delete", vec![family.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    events.assert_dispatched::<AttributeFamilyDeleting>();
    events.assert_dispatched::<AttributeFamilyDeleted>();
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_delete_the_default_attribute_family(app: Application) -> laravel::Result<()> {
    let attribute_family = default_family().await?;

    let admin = login_as_admin().await?;

    app.delete(route_with(
        "admin.catalog.families.delete",
        vec![attribute_family.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_bad_request()
    .assert_json_path(
        "message",
        trans("admin::app.catalog.families.default-delete-error", &[]),
    );

    app.assert_database_has("attribute_families", json!({ "id": attribute_family.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_still_open_the_create_family_screen_when_the_default_family_is_missing(
    app: Application,
) -> laravel::Result<()> {
    AttributeFamily::factory().create().await?;

    update!(AttributeFamily::query().filter(AttributeFamily::code.eq(AttributeFamily::DEFAULT_CODE)) {
        code: unique_family_code(),
    })
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.catalog.families.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.families.create.title", &[]));
    Ok(())
}
