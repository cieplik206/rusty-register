//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/CategoryTest.php`.

use app::events::{
    CategoryCreated, CategoryCreating, CategoryDeleted, CategoryDeleting, CategoryUpdated, CategoryUpdating,
};
use app::models::attribute::Attribute;
use app::models::category::{Category, CategoryTranslation};
use app::models::core::Channel;
use app::models::user::Admin;
use app::support::core;
use app::support::routes::Param;
use app::support::translator::{self, trans};
use laravel::event;
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{admin_session, assert_see_text, fake, form_fields, login_as_admin, route, route_with};

/// `createCategory($attributes)`: a category with its translation record via the factory.
async fn create_category() -> laravel::Result<Category> {
    Category::factory().has_translations().create().await
}

/// `createCategory(['parent_id' => $parentId])`.
async fn create_child_category(parent_id: u32) -> laravel::Result<Category> {
    Category::factory()
        .has_translations()
        .create()
        .parent_id(parent_id)
        .await
}

/// `filterableAttributeIds()`: the filterable attribute ids the `CategoryRequest` validation
/// requires.
async fn filterable_attribute_ids() -> laravel::Result<Vec<u32>> {
    Attribute::query()
        .filter(Attribute::is_filterable.eq(true))
        .pluck(Attribute::id)
        .await
}

/// The category's translation in the current locale, which `$category->name`, `->slug` and
/// `->description` read.
async fn translation(category_id: u32) -> laravel::Result<CategoryTranslation> {
    CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.eq(category_id))
        .filter(CategoryTranslation::locale.eq(translator::locale()))
        .first_or_fail()
        .await
}

/// `categoryTreeHas($nodes, $id)`: whether a category id appears anywhere in the tree nodes.
fn category_tree_has(nodes: &Value, id: u32) -> bool {
    nodes.as_array().is_some_and(|nodes| {
        nodes
            .iter()
            .any(|node| node["id"].as_u64() == Some(u64::from(id)) || category_tree_has(&node["children"], id))
    })
}

/// `core()->getRequestedLocaleCode()`.
async fn requested_locale_code() -> laravel::Result<String> {
    Ok(core::load().await?.requested_locale_code())
}

/// `getJson($url, ['X-Requested-With' => 'XMLHttpRequest'])`: the datagrid's JSON.
async fn datagrid(app: &Application, admin: &Admin, url: String) -> TestResponse {
    app.get(url)
        .with_session(admin_session(admin))
        .header("accept", "application/json")
        .header("x-requested-with", "XMLHttpRequest")
        .await
}

/// `route('admin.catalog.categories.index', ['filters' => [$column => [$value]]])`.
fn filtered_index(column: &str, value: impl ToString) -> String {
    route_with(
        "admin.catalog.categories.index",
        vec![Param::Named(format!("filters[{column}][0]"), value.to_string())],
    )
}

/// `UploadedFile::fake()->image($name)`: a 10x10 PNG named `$name`.
fn fake_image(name: &str) -> Attachment {
    Attachment::fake_image("image.png", 10, 10).named(name)
}

/// `assertOnlyJsonValidationErrors($fields)`: the listed fields, and no other, have errors.
fn assert_only_json_validation_errors(response: &TestResponse, fields: &[&str]) {
    response.assert_invalid(fields);

    let json = response.json();
    let mut keys: Vec<String> = json["errors"]
        .as_object()
        .map(|errors| errors.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort();
    let mut expected: Vec<String> = fields.iter().map(|field| (*field).to_owned()).collect();
    expected.sort();

    assert_eq!(keys, expected, "expected validation errors only for {fields:?}");
}

/// The `id` of each item of `data`, as `->json('data.*.id')` reads it.
fn data_ids(response: &TestResponse) -> Vec<u64> {
    response.json()["data"]
        .as_array()
        .map(|items| items.iter().filter_map(|item| item["id"].as_u64()).collect())
        .unwrap_or_default()
}

// Index

#[laravel::test]
async fn should_return_the_category_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.catalog.categories.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.categories.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_return_category_listing_via_datagrid(app: Application) -> laravel::Result<()> {
    let category = create_category().await?;

    let admin = login_as_admin().await?;

    datagrid(&app, &admin, route("admin.catalog.categories.index"))
        .await
        .assert_ok()
        .assert_json_path("records.0.category_id", category.id);
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_category_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.catalog.categories.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

#[laravel::test]
async fn should_show_the_parent_category_of_each_category_in_the_listing(app: Application) -> laravel::Result<()> {
    let parent = create_category().await?;

    let category = create_child_category(parent.id).await?;

    let admin = login_as_admin().await?;

    datagrid(&app, &admin, filtered_index("category_id", category.id))
        .await
        .assert_ok()
        .assert_json_path("records.0.category_id", category.id)
        .assert_json_path("records.0.parent_name", translation(parent.id).await?.name);
    Ok(())
}

#[laravel::test]
async fn should_leave_the_parent_category_empty_for_the_root_category_in_the_listing(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    datagrid(&app, &admin, filtered_index("category_id", 1))
        .await
        .assert_ok()
        .assert_json_path("records.0.category_id", 1)
        .assert_json_path("records.0.parent_name", Value::Null);
    Ok(())
}

#[laravel::test]
async fn should_offer_only_parent_categories_as_options_in_the_parent_category_filter(
    app: Application,
) -> laravel::Result<()> {
    let parent = create_category().await?;
    let parent_name = translation(parent.id).await?.name;

    let category = create_child_category(parent.id).await?;

    let mut category_translation = translation(category.id).await?;
    update!(category_translation {
        name: format!("Child of {parent_name}"),
    })
    .await?;
    let category_name = category_translation.name.clone();

    let admin = login_as_admin().await?;

    let response = datagrid(&app, &admin, route("admin.catalog.categories.index")).await;
    response.assert_ok();

    let json = response.json();
    let column = json["columns"]
        .as_array()
        .and_then(|columns| columns.iter().find(|column| column["index"] == "parent_name"))
        .cloned()
        .unwrap_or(Value::Null);

    let options = column["filterable_options"].as_array().cloned().unwrap_or_default();
    let values: Vec<Value> = options.iter().map(|option| option["value"].clone()).collect();

    assert_eq!(column["filterable_type"], "dropdown");
    assert!(options.contains(&json!({ "label": parent_name, "value": parent_name })));
    assert!(!values.contains(&json!(category_name)));
    Ok(())
}

/// `it('should search and filter the category listing by [column]')`.
async fn should_search_and_filter_the_category_listing_by_column(
    app: Application,
    column: &str,
) -> laravel::Result<()> {
    let parent = create_category().await?;

    let category = Category::factory()
        .has_translations()
        .create()
        .parent_id(parent.id)
        .position(9)
        .await?;

    let value = match column {
        "all" | "name" => translation(category.id).await?.name,
        "parent_name" => translation(parent.id).await?.name,
        "position" => category.position.to_string(),
        "status" => if category.status { "1" } else { "" }.to_owned(),
        other => unreachable!("no dataset row [{other}]"),
    };

    let admin = login_as_admin().await?;

    datagrid(&app, &admin, filtered_index(column, value))
        .await
        .assert_ok()
        .assert_json_path("records.0.category_id", category.id);
    Ok(())
}

#[laravel::test]
#[allow(non_snake_case)]
async fn should_search_and_filter_the_category_listing_by_column__dataset_search_box(
    app: Application,
) -> laravel::Result<()> {
    should_search_and_filter_the_category_listing_by_column(app, "all").await
}

#[laravel::test]
#[allow(non_snake_case)]
async fn should_search_and_filter_the_category_listing_by_column__dataset_name(
    app: Application,
) -> laravel::Result<()> {
    should_search_and_filter_the_category_listing_by_column(app, "name").await
}

#[laravel::test]
#[allow(non_snake_case)]
async fn should_search_and_filter_the_category_listing_by_column__dataset_parent_category(
    app: Application,
) -> laravel::Result<()> {
    should_search_and_filter_the_category_listing_by_column(app, "parent_name").await
}

#[laravel::test]
#[allow(non_snake_case)]
async fn should_search_and_filter_the_category_listing_by_column__dataset_position(
    app: Application,
) -> laravel::Result<()> {
    should_search_and_filter_the_category_listing_by_column(app, "position").await
}

#[laravel::test]
#[allow(non_snake_case)]
async fn should_search_and_filter_the_category_listing_by_column__dataset_status(
    app: Application,
) -> laravel::Result<()> {
    should_search_and_filter_the_category_listing_by_column(app, "status").await
}

// Create

#[laravel::test]
async fn should_return_the_category_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.catalog.categories.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.categories.create.title", &[]));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_new_category(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let slug = fake(|fake| fake.unique().slug());

    // `postJson` with `UploadedFile`s sends the files alongside the JSON fields.
    app.post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", fake_image("logo.png"))
        .attach("banner_path[0]", fake_image("banner.png"))
        .form(form_fields(json!({
            "slug": slug,
            "name": "Test Category",
            "position": 1,
            "description": "A test category description.",
            "attributes": filterable_attribute_ids().await?,
        })))
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    app.assert_database_has(
        "category_translations",
        json!({ "slug": slug, "name": "Test Category" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_store_a_category_without_images(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let slug = fake(|fake| fake.unique().slug());

    app.post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "slug": slug,
            "name": "No Images Category",
            "position": 2,
            "attributes": filterable_attribute_ids().await?,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    app.assert_database_has(
        "category_translations",
        json!({ "slug": slug, "name": "No Images Category" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_store_a_category_with_display_mode_products_only_without_requiring_description(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "slug": fake(|fake| fake.unique().slug()),
            "name": "Products Only",
            "position": 1,
            "display_mode": "products_only",
            "attributes": filterable_attribute_ids().await?,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["slug"])
        .assert_invalid(&["position"])
        .assert_invalid(&["attributes"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_description_is_missing_for_products_and_description_display_mode(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "display_mode": "products_and_description" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["description"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_description_is_missing_for_description_only_display_mode(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "display_mode": "description_only" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["description"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_slug_is_already_taken(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "slug": "root",
            "name": "Duplicate Slug",
            "position": 1,
            "attributes": filterable_attribute_ids().await?,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["slug"]);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_slug_longer_than_the_slug_column_holds_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "slug": "a".repeat(256),
            "name": "Long Slug",
            "position": 1,
            "attributes": filterable_attribute_ids().await?,
        }))
        .await;

    response.assert_unprocessable();
    assert_only_json_validation_errors(&response, &["slug"]);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_slug_that_is_not_a_slug_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "slug": "casual wear/sale",
            "name": "Not A Slug",
            "position": 1,
            "attributes": filterable_attribute_ids().await?,
        }))
        .await;

    response.assert_unprocessable();
    assert_only_json_validation_errors(&response, &["slug"]);

    app.assert_database_missing("category_translations", json!({ "slug": "casual wear/sale" }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_logo_path_is_not_an_array_of_images(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "logo_path": fake(|fake| fake.word()) }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["logo_path"]);
    Ok(())
}

#[laravel::test]
async fn should_name_the_logo_and_banner_by_their_labels_when_they_are_not_images(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    // `postJson` with `UploadedFile`s sends the files alongside the JSON fields.
    app.post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[image_0]", fake_image("logo.php"))
        .attach("banner_path[image_0]", fake_image("banner.php"))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[
            ("logo_path.image_0", "The Logo field"),
            ("banner_path.image_0", "The Banner field"),
        ]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_image_files_have_invalid_extensions(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    // `postJson` with `UploadedFile`s sends the files alongside the JSON fields.
    app.post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", fake_image("logo.php"))
        .attach("banner_path[0]", fake_image("banner.js"))
        .form(form_fields(json!({
            "slug": fake(|fake| fake.unique().slug()),
            "name": "Bad Images",
            "position": 1,
            "attributes": filterable_attribute_ids().await?,
        })))
        .await
        .assert_unprocessable()
        .assert_invalid(&["logo_path.0"])
        .assert_invalid(&["banner_path.0"]);
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_storing_a_category(app: Application) -> laravel::Result<()> {
    let events = event::fake();

    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "slug": fake(|fake| fake.unique().slug()),
            "name": "Event Category",
            "position": 1,
            "attributes": filterable_attribute_ids().await?,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    events.assert_dispatched::<CategoryCreating>();
    events.assert_dispatched::<CategoryCreated>();
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_category_edit_page(app: Application) -> laravel::Result<()> {
    let category = create_category().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.catalog.categories.edit", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.categories.edit.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_return_404_for_a_non_existent_category_edit_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route_with("admin.catalog.categories.edit", vec![99999.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_a_category(app: Application) -> laravel::Result<()> {
    let category = create_category().await?;
    let slug = translation(category.id).await?.slug;

    let locale_code = requested_locale_code().await?;

    let admin = login_as_admin().await?;

    // `putJson` with `UploadedFile`s sends the files alongside the JSON fields.
    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", fake_image("logo.png"))
        .attach("banner_path[0]", fake_image("banner.png"))
        .form(form_fields(json!({
            locale_code.clone(): {
                "name": "Updated Name",
                "description": "Updated description.",
                "slug": slug,
            },
            "locale": locale_code,
            "attributes": filterable_attribute_ids().await?,
            "position": 3,
        })))
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    app.assert_database_has(
        "category_translations",
        json!({
            "category_id": category.id,
            "name": "Updated Name",
            "description": "Updated description.",
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_disable_visible_in_menu_when_status_is_set_to_zero_on_update(app: Application) -> laravel::Result<()> {
    let category = create_category().await?;
    let category_translation = translation(category.id).await?;

    let locale_code = requested_locale_code().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            locale_code.clone(): {
                "name": category_translation.name,
                "description": category_translation.description.unwrap_or_else(|| "Test description.".into()),
                "slug": category_translation.slug,
            },
            "locale": locale_code,
            "attributes": filterable_attribute_ids().await?,
            "position": 1,
            "status": 0,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    assert!(!Category::find_or_fail(category.id).await?.status);
    Ok(())
}

#[laravel::test]
async fn should_enable_visible_in_menu_when_status_is_set_to_one_on_update(app: Application) -> laravel::Result<()> {
    let mut category = create_category().await?;

    update!(category { status: false }).await?;

    let category_translation = translation(category.id).await?;

    let locale_code = requested_locale_code().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            locale_code.clone(): {
                "name": category_translation.name,
                "description": category_translation.description.unwrap_or_else(|| "Test description.".into()),
                "slug": category_translation.slug,
            },
            "locale": locale_code,
            "attributes": filterable_attribute_ids().await?,
            "position": 1,
            "status": 1,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    assert!(Category::find_or_fail(category.id).await?.status);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let category = create_category().await?;

    let locale_code = requested_locale_code().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&[&format!("{locale_code}.name")])
        .assert_invalid(&[&format!("{locale_code}.slug")])
        .assert_invalid(&["position"])
        .assert_invalid(&["attributes"]);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_slug_longer_than_the_slug_column_holds_on_update(app: Application) -> laravel::Result<()> {
    let category = create_category().await?;

    let locale_code = requested_locale_code().await?;

    let admin = login_as_admin().await?;

    let response = app
        .put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            locale_code.clone(): {
                "name": "Long Slug",
                "slug": "a".repeat(256),
            },
            "locale": locale_code,
            "attributes": filterable_attribute_ids().await?,
            "position": 1,
        }))
        .await;

    let slug_field = format!("{locale_code}.slug");

    response.assert_unprocessable();
    assert_only_json_validation_errors(&response, &[&slug_field]);
    response.assert_invalid_messages(&[(
        &slug_field,
        &trans(
            "validation.max.string",
            &[
                ("attribute", &trans("admin::app.catalog.categories.edit.slug", &[])),
                ("max", "255"),
            ],
        ),
    )]);
    Ok(())
}

#[laravel::test]
async fn should_keep_a_name_longer_than_255_characters_in_full_since_the_name_column_is_text(
    app: Application,
) -> laravel::Result<()> {
    let category = create_category().await?;
    let slug = translation(category.id).await?.slug;

    let locale_code = requested_locale_code().await?;

    let name = "Casual Wear ".repeat(30);

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            locale_code.clone(): {
                "name": name,
                "slug": slug,
            },
            "locale": locale_code,
            "attributes": filterable_attribute_ids().await?,
            "position": 1,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    app.assert_database_has(
        "category_translations",
        json!({
            "category_id": category.id,
            "locale": locale_code,
            "name": name.trim(),
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_description_is_missing_for_products_and_description_on_update(
    app: Application,
) -> laravel::Result<()> {
    let category = create_category().await?;

    let locale_code = requested_locale_code().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({ "display_mode": "products_and_description" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&[&format!("{locale_code}.description")]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_image_files_have_invalid_extensions_on_update(
    app: Application,
) -> laravel::Result<()> {
    let category = create_category().await?;
    let slug = translation(category.id).await?.slug;

    let locale_code = requested_locale_code().await?;

    let admin = login_as_admin().await?;

    // `putJson` with `UploadedFile`s sends the files alongside the JSON fields.
    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", fake_image("logo.py"))
        .attach("banner_path[0]", fake_image("banner.js"))
        .form(form_fields(json!({
            locale_code.clone(): {
                "name": "Test",
                "slug": slug,
            },
            "locale": locale_code,
            "attributes": filterable_attribute_ids().await?,
            "position": 1,
        })))
        .await
        .assert_unprocessable()
        .assert_invalid(&["logo_path.0"])
        .assert_invalid(&["banner_path.0"]);
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_updating_a_category(app: Application) -> laravel::Result<()> {
    let events = event::fake();

    let category = create_category().await?;
    let slug = translation(category.id).await?.slug;

    let locale_code = requested_locale_code().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            locale_code.clone(): {
                "name": "Updated",
                "slug": slug,
            },
            "locale": locale_code,
            "attributes": filterable_attribute_ids().await?,
            "position": 1,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    events.assert_dispatched::<CategoryUpdating>();
    events.assert_dispatched::<CategoryUpdated>();
    Ok(())
}

// Destroy

#[laravel::test]
async fn should_delete_a_category(app: Application) -> laravel::Result<()> {
    let category = create_category().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with("admin.catalog.categories.delete", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.categories.delete-success", &[]));

    app.assert_database_missing("categories", json!({ "id": category.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_not_delete_the_root_category(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with("admin.catalog.categories.delete", vec![1.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_bad_request();
    assert_see_text(
        &response,
        &trans("admin::app.catalog.categories.delete-category-root", &[]),
    );

    app.assert_database_has("categories", json!({ "id": 1 })).await;
    Ok(())
}

#[laravel::test]
async fn should_not_delete_a_channel_root_category(app: Application) -> laravel::Result<()> {
    let root_category = Category::factory()
        .has_translations()
        .create()
        .parent_id(None::<u32>)
        .await?;

    create!(Channel::factory() {
        root_category_id: root_category.id,
    })
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.catalog.categories.delete",
            vec![root_category.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_bad_request();
    assert_see_text(
        &response,
        &trans("admin::app.catalog.categories.delete-category-root", &[]),
    );

    app.assert_database_has("categories", json!({ "id": root_category.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_return_404_when_deleting_a_non_existent_category(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.delete(route_with("admin.catalog.categories.delete", vec![99999.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_deleting_a_category(app: Application) -> laravel::Result<()> {
    let events = event::fake();

    let category = create_category().await?;

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.catalog.categories.delete", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    events.assert_dispatched::<CategoryDeleting>();
    events.assert_dispatched::<CategoryDeleted>();
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_categories(app: Application) -> laravel::Result<()> {
    let categories = Category::factory().has_translations().count(3).create().await?;
    let ids: Vec<u32> = categories.iter().map(|category| category.id).collect();

    let admin = login_as_admin().await?;

    let response = app
        .post(route("admin.catalog.categories.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": ids }))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.categories.delete-success", &[]));

    for category in &categories {
        app.assert_database_missing("categories", json!({ "id": category.id }))
            .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_reject_mass_delete_when_root_category_is_included(app: Application) -> laravel::Result<()> {
    let category = create_category().await?;

    let admin = login_as_admin().await?;

    let response = app
        .post(route("admin.catalog.categories.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": [1, category.id] }))
        .await;

    response.assert_bad_request();
    assert_see_text(
        &response,
        &trans("admin::app.catalog.categories.delete-category-root", &[]),
    );

    app.assert_database_has("categories", json!({ "id": 1 })).await;
    app.assert_database_has("categories", json!({ "id": category.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_mass_delete_validation_when_indices_are_missing(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.categories.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["indices"]);
    Ok(())
}

// Mass Update

#[laravel::test]
async fn should_mass_update_category_status_to_active(app: Application) -> laravel::Result<()> {
    let categories = Category::factory()
        .inactive()
        .has_translations()
        .count(3)
        .create()
        .await?;
    let ids: Vec<u32> = categories.iter().map(|category| category.id).collect();

    let admin = login_as_admin().await?;

    let response = app
        .post(route("admin.catalog.categories.mass_update"))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": ids, "value": 1 }))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.categories.update-success", &[]));

    for category in &categories {
        app.assert_database_has("categories", json!({ "id": category.id, "status": true }))
            .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_mass_update_category_status_to_inactive(app: Application) -> laravel::Result<()> {
    let categories = Category::factory()
        .has_translations()
        .count(3)
        .state(|category, _| category.status(true))
        .create()
        .await?;
    let ids: Vec<u32> = categories.iter().map(|category| category.id).collect();

    let admin = login_as_admin().await?;

    let response = app
        .post(route("admin.catalog.categories.mass_update"))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": ids, "value": 0 }))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.categories.update-success", &[]));

    for category in &categories {
        app.assert_database_has("categories", json!({ "id": category.id, "status": false }))
            .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_fail_mass_update_validation_when_indices_or_value_are_missing(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.categories.mass_update"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["indices"])
        .assert_invalid(&["value"]);
    Ok(())
}

// Search

#[laravel::test]
async fn should_search_categories_by_name(app: Application) -> laravel::Result<()> {
    let category = create_category().await?;
    let name = translation(category.id).await?.name;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with(
            "admin.catalog.categories.search",
            vec![Param::Named("query".into(), name)],
        ))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await;

    response.assert_ok();
    let ids = data_ids(&response);

    assert!(ids.contains(&u64::from(category.id)));
    Ok(())
}

#[laravel::test]
async fn should_find_a_category_by_name_when_another_one_matches_the_same_query(
    app: Application,
) -> laravel::Result<()> {
    let category = create_category().await?;
    let name = translation(category.id).await?.name;

    let same_name = create_category().await?;

    update!(CategoryTranslation::query().filter(CategoryTranslation::category_id.eq(same_name.id)) {
        name: name.clone(),
    })
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with(
            "admin.catalog.categories.search",
            vec![Param::Named("query".into(), name)],
        ))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await;

    response.assert_ok();
    let ids = data_ids(&response);

    assert!(ids.contains(&u64::from(category.id)));
    assert!(ids.contains(&u64::from(same_name.id)));
    Ok(())
}

#[laravel::test]
async fn should_return_empty_results_for_non_matching_search_query(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.catalog.categories.search",
        vec![Param::Named("query".into(), "nonexistent_category_xyz_99999".into())],
    ))
    .with_session(admin_session(&admin))
    .header("accept", "application/json")
    .await
    .assert_ok()
    .assert_json_path("total", 0);
    Ok(())
}

// Tree

#[laravel::test]
async fn should_return_the_category_tree(app: Application) -> laravel::Result<()> {
    let parent = create_category().await?;

    let child = create_child_category(parent.id).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.catalog.categories.tree"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await;

    response.assert_ok();
    let tree = response.json()["data"].clone();

    let top_level_ids: Vec<u64> = tree
        .as_array()
        .map(|nodes| nodes.iter().filter_map(|node| node["id"].as_u64()).collect())
        .unwrap_or_default();

    assert!(category_tree_has(&tree, parent.id));
    assert!(category_tree_has(&tree, child.id));
    assert!(!top_level_ids.contains(&u64::from(child.id)));
    Ok(())
}
