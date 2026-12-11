//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/AttributeTest.php`.

use app::events::{
    AttributeCreated, AttributeCreating, AttributeDeleted, AttributeDeleting, AttributeUpdated, AttributeUpdating,
};
use app::models::attribute::{Attribute, AttributeOption};
use app::support::faker::lexify;
use app::support::routes::Param;
use app::support::translator::trans;
use laravel::event;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, form_fields, login_as_admin, route, route_with};

/// Expands a dataset: one test per row, each calling the shared test body with the row's value.
macro_rules! with_dataset {
    ($body:ident: $($name:ident => $value:expr),* $(,)?) => {
        $(
            #[allow(non_snake_case)]
            #[laravel::test]
            async fn $name(app: Application) -> laravel::Result<()> {
                $body(&app, $value).await
            }
        )*
    };
}

/// `fake()->unique()->lexify('attr_??????????')`.
fn attribute_code() -> String {
    fake(|fake| lexify(fake, "attr_??????????"))
}

/// The attribute stored under `code`, with its options loaded.
async fn attribute_with_options(code: &str) -> laravel::Result<Option<Attribute>> {
    let attribute = Attribute::query().filter(Attribute::code.eq(code)).first().await?;

    let Some(mut attribute) = attribute else {
        return Ok(None);
    };

    attribute.load(Attribute::options).await?;

    Ok(Some(attribute))
}

// Index

#[laravel::test]
async fn should_return_the_attribute_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.catalog.attributes.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.attributes.index.title", &[]));
    assert_see_text(&response, &trans("admin::app.catalog.attributes.index.create-btn", &[]));
    Ok(())
}

#[laravel::test]
async fn should_return_attribute_listing_via_datagrid(app: Application) -> laravel::Result<()> {
    let attribute = Attribute::factory().create().await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.catalog.attributes.index",
        vec![Param::Named("filters[id][0]".into(), attribute.id.to_string())],
    ))
    .with_session(admin_session(&admin))
    .header("accept", "application/json")
    .header("x-requested-with", "XMLHttpRequest")
    .await
    .assert_ok()
    .assert_json_count_at("records", 1)
    .assert_json_path("records.0.id", attribute.id)
    .assert_json_path("records.0.code", attribute.code.as_str());
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_attribute_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.catalog.attributes.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_attribute_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.catalog.attributes.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.attributes.create.title", &[]));
    assert_see_text(&response, &trans("admin::app.catalog.attributes.create.save-btn", &[]));
    Ok(())
}

// Store — All Attribute Types

/// `it('should store a [type] attribute')`.
async fn store_a_type_attribute(app: &Application, r#type: &str) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = attribute_code();

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "admin_name": format!("Test {type} attribute"),
            "type": r#type,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    app.assert_database_has("attributes", json!({ "code": code, "type": r#type }))
        .await;
    Ok(())
}

with_dataset! { store_a_type_attribute:
    should_store_a_type_attribute__dataset_text => "text",
    should_store_a_type_attribute__dataset_textarea => "textarea",
    should_store_a_type_attribute__dataset_price => "price",
    should_store_a_type_attribute__dataset_boolean => "boolean",
    should_store_a_type_attribute__dataset_select => "select",
    should_store_a_type_attribute__dataset_multiselect => "multiselect",
    should_store_a_type_attribute__dataset_date => "date",
    should_store_a_type_attribute__dataset_datetime => "datetime",
    should_store_a_type_attribute__dataset_image => "image",
    should_store_a_type_attribute__dataset_file => "file",
    should_store_a_type_attribute__dataset_checkbox => "checkbox",
}

// Store — Option-Based Types With Options

/// `it('should store a [type] attribute with options')`.
async fn store_a_type_attribute_with_options(app: &Application, r#type: &str) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = attribute_code();

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "admin_name": format!("Test {type} with options"),
            "type": r#type,
            "options": [
                { "admin_name": "Option A", "sort_order": 1 },
                { "admin_name": "Option B", "sort_order": 2 },
                { "admin_name": "Option C", "sort_order": 3 },
            ],
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    let attribute = attribute_with_options(&code).await?;

    assert!(attribute.is_some(), "expected the attribute [{code}] to be stored");
    assert_eq!(attribute.expect("the attribute is stored").options.len(), 3);
    Ok(())
}

with_dataset! { store_a_type_attribute_with_options:
    should_store_a_type_attribute_with_options__dataset_select => "select",
    should_store_a_type_attribute_with_options__dataset_multiselect => "multiselect",
    should_store_a_type_attribute_with_options__dataset_checkbox => "checkbox",
}

/// `it('should ignore options for non-option [type] attributes')`.
async fn ignore_options_for_non_option_type_attributes(app: &Application, r#type: &str) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = attribute_code();

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "admin_name": format!("Test {type} ignores options"),
            "type": r#type,
            "options": [
                { "admin_name": "Should be ignored", "sort_order": 1 },
            ],
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    let attribute = attribute_with_options(&code).await?.expect("the attribute is stored");

    assert_eq!(attribute.options.len(), 0);
    Ok(())
}

with_dataset! { ignore_options_for_non_option_type_attributes:
    should_ignore_options_for_non_option_type_attributes__dataset_text => "text",
    should_ignore_options_for_non_option_type_attributes__dataset_textarea => "textarea",
    should_ignore_options_for_non_option_type_attributes__dataset_price => "price",
    should_ignore_options_for_non_option_type_attributes__dataset_boolean => "boolean",
    should_ignore_options_for_non_option_type_attributes__dataset_date => "date",
    should_ignore_options_for_non_option_type_attributes__dataset_datetime => "datetime",
    should_ignore_options_for_non_option_type_attributes__dataset_image => "image",
    should_ignore_options_for_non_option_type_attributes__dataset_file => "file",
}

// Store — Boolean Default Value

#[laravel::test]
async fn should_store_a_boolean_attribute_with_valid_default_value(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": attribute_code(),
            "admin_name": "Test Boolean Attribute",
            "type": "boolean",
            "default_value": 1,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));
    Ok(())
}

/// The create form sends the default value empty; Bagisto's non-strict MySQL stores `0`.
#[laravel::test]
async fn should_store_a_boolean_attribute_whose_default_value_is_left_empty(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;
    let code = attribute_code();

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "admin_name": "Boolean Empty Default",
            "type": "boolean",
            "default_value": "",
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    app.assert_database_has("attributes", json!({ "code": code, "default_value": 0 }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_for_invalid_boolean_default_value_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": attribute_code(),
            "admin_name": "Boolean Invalid",
            "type": "boolean",
            "default_value": 5,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["default_value"]);
    Ok(())
}

// Store — Business Logic: Filterable, Configurable, Locale

/// `it('should force is_filterable to 0 for non-filterable [type] attributes')`.
async fn force_is_filterable_to_0_for_non_filterable_type_attributes(
    app: &Application,
    r#type: &str,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = attribute_code();

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "admin_name": "Filterable test",
            "type": r#type,
            "is_filterable": 1,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    app.assert_database_has("attributes", json!({ "code": code, "is_filterable": false }))
        .await;
    Ok(())
}

with_dataset! { force_is_filterable_to_0_for_non_filterable_type_attributes:
    should_force_is_filterable_to_0_for_non_filterable_type_attributes__dataset_text => "text",
    should_force_is_filterable_to_0_for_non_filterable_type_attributes__dataset_textarea => "textarea",
    should_force_is_filterable_to_0_for_non_filterable_type_attributes__dataset_date => "date",
    should_force_is_filterable_to_0_for_non_filterable_type_attributes__dataset_datetime => "datetime",
    should_force_is_filterable_to_0_for_non_filterable_type_attributes__dataset_image => "image",
    should_force_is_filterable_to_0_for_non_filterable_type_attributes__dataset_file => "file",
}

/// `it('should allow is_filterable for filterable [type] attributes')`.
async fn allow_is_filterable_for_filterable_type_attributes(app: &Application, r#type: &str) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = attribute_code();

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "admin_name": "Filterable test",
            "type": r#type,
            "is_filterable": 1,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    app.assert_database_has("attributes", json!({ "code": code, "is_filterable": true }))
        .await;
    Ok(())
}

with_dataset! { allow_is_filterable_for_filterable_type_attributes:
    should_allow_is_filterable_for_filterable_type_attributes__dataset_price => "price",
    should_allow_is_filterable_for_filterable_type_attributes__dataset_select => "select",
    should_allow_is_filterable_for_filterable_type_attributes__dataset_multiselect => "multiselect",
    should_allow_is_filterable_for_filterable_type_attributes__dataset_boolean => "boolean",
    should_allow_is_filterable_for_filterable_type_attributes__dataset_checkbox => "checkbox",
}

#[laravel::test]
async fn should_force_value_per_channel_and_value_per_locale_to_0_when_is_configurable_is_set(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = attribute_code();

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "admin_name": "Configurable test",
            "type": "select",
            "is_configurable": 1,
            "value_per_channel": 1,
            "value_per_locale": 1,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    app.assert_database_has(
        "attributes",
        json!({ "code": code, "value_per_channel": false, "value_per_locale": false }),
    )
    .await;
    Ok(())
}

/// `it('should unset value_per_locale for [type] attributes')`.
async fn unset_value_per_locale_for_type_attributes(app: &Application, r#type: &str) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = attribute_code();

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "admin_name": "Locale unset test",
            "type": r#type,
            "value_per_locale": 1,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    let attribute = Attribute::query()
        .filter(Attribute::code.eq(code.as_str()))
        .first_or_fail()
        .await?;

    assert!(!attribute.value_per_locale);
    Ok(())
}

with_dataset! { unset_value_per_locale_for_type_attributes:
    should_unset_value_per_locale_for_type_attributes__dataset_select => "select",
    should_unset_value_per_locale_for_type_attributes__dataset_multiselect => "multiselect",
    should_unset_value_per_locale_for_type_attributes__dataset_boolean => "boolean",
}

// Store — Swatch Types

/// `it('should store a select attribute with [swatch_type] swatch type')`.
async fn store_a_select_attribute_with_swatch_type(app: &Application, swatch_type: &str) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = attribute_code();

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "admin_name": format!("Swatch {swatch_type}"),
            "type": "select",
            "swatch_type": swatch_type,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    app.assert_database_has("attributes", json!({ "code": code, "swatch_type": swatch_type }))
        .await;
    Ok(())
}

with_dataset! { store_a_select_attribute_with_swatch_type:
    should_store_a_select_attribute_with_swatch_type_swatch_type__dataset_dropdown => "dropdown",
    should_store_a_select_attribute_with_swatch_type_swatch_type__dataset_color => "color",
    should_store_a_select_attribute_with_swatch_type_swatch_type__dataset_image => "image",
    should_store_a_select_attribute_with_swatch_type_swatch_type__dataset_text => "text",
}

// Store — Validation Types

/// `it('should store a text attribute with [validation] validation')`.
async fn store_a_text_attribute_with_validation(app: &Application, validation: &str) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = attribute_code();

    let mut payload = json!({
        "code": code,
        "admin_name": format!("Validation {validation}"),
        "type": "text",
        "validation": validation,
    });

    if validation == "regex" {
        payload["regex"] = json!("/^[A-Za-z0-9]+$/");
    }

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(payload)
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    app.assert_database_has("attributes", json!({ "code": code, "validation": validation }))
        .await;
    Ok(())
}

with_dataset! { store_a_text_attribute_with_validation:
    should_store_a_text_attribute_with_validation_validation__dataset_numeric => "numeric",
    should_store_a_text_attribute_with_validation_validation__dataset_email => "email",
    should_store_a_text_attribute_with_validation_validation__dataset_decimal => "decimal",
    should_store_a_text_attribute_with_validation_validation__dataset_url => "url",
    should_store_a_text_attribute_with_validation_validation__dataset_regex => "regex",
}

// Store — Validation Errors

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["admin_name"])
        .assert_invalid(&["type"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_code_starts_with_a_number(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": "123invalid",
            "admin_name": "Invalid Code",
            "type": "text",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_code_contains_special_characters(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": "invalid-code!",
            "admin_name": "Invalid Code",
            "type": "text",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_code_is_a_reserved_word(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": "type",
            "admin_name": "Reserved Code",
            "type": "text",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": "attribute_family_id",
            "admin_name": "Reserved Code",
            "type": "text",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_code_already_exists_on_store(app: Application) -> laravel::Result<()> {
    let existing = Attribute::factory().create().await?;

    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": existing.code,
            "admin_name": "Duplicate Code",
            "type": "text",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_show_an_image_swatch_that_is_not_an_image_on_the_page_it_returns_to_on_store(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    // `UploadedFile::fake()->image('swatch.php')`: a 10x10 PNG named `swatch.php`.
    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .from(&route("admin.catalog.attributes.create"))
        .attach(
            "options[option_0][swatch_value]",
            Attachment::fake_image("swatch.png", 10, 10).named("swatch.php"),
        )
        .form(form_fields(json!({
            "code": "bad_swatch",
            "admin_name": "Bad Swatch",
            "type": "select",
        })))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_see("The Image Swatch field");
    Ok(())
}

// Store — Events

/// `it('should dispatch create events when storing a [type] attribute')`.
async fn dispatch_create_events_when_storing_a_type_attribute(app: &Application, r#type: &str) -> laravel::Result<()> {
    let events = event::fake();

    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": attribute_code(),
            "admin_name": format!("Event {type} attribute"),
            "type": r#type,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    events.assert_dispatched::<AttributeCreating>();
    events.assert_dispatched::<AttributeCreated>();
    Ok(())
}

with_dataset! { dispatch_create_events_when_storing_a_type_attribute:
    should_dispatch_create_events_when_storing_a_type_attribute__dataset_text => "text",
    should_dispatch_create_events_when_storing_a_type_attribute__dataset_textarea => "textarea",
    should_dispatch_create_events_when_storing_a_type_attribute__dataset_price => "price",
    should_dispatch_create_events_when_storing_a_type_attribute__dataset_boolean => "boolean",
    should_dispatch_create_events_when_storing_a_type_attribute__dataset_select => "select",
    should_dispatch_create_events_when_storing_a_type_attribute__dataset_multiselect => "multiselect",
    should_dispatch_create_events_when_storing_a_type_attribute__dataset_date => "date",
    should_dispatch_create_events_when_storing_a_type_attribute__dataset_datetime => "datetime",
    should_dispatch_create_events_when_storing_a_type_attribute__dataset_image => "image",
    should_dispatch_create_events_when_storing_a_type_attribute__dataset_file => "file",
    should_dispatch_create_events_when_storing_a_type_attribute__dataset_checkbox => "checkbox",
}

// Edit

#[laravel::test]
async fn should_return_the_attribute_edit_page(app: Application) -> laravel::Result<()> {
    let attribute = Attribute::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.catalog.attributes.edit", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.attributes.edit.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_return_404_for_a_non_existent_attribute_edit_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route_with("admin.catalog.attributes.edit", vec![99999.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_attribute(app: Application) -> laravel::Result<()> {
    let attribute = create!(Attribute::factory() { r#type: "text" }).await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.attributes.update", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": attribute.code,
            "admin_name": "Updated Admin Name",
            "type": attribute.r#type,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    app.assert_database_has(
        "attributes",
        json!({ "id": attribute.id, "admin_name": "Updated Admin Name" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let attribute = Attribute::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.attributes.update", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["admin_name"])
        .assert_invalid(&["type"]);
    Ok(())
}

#[laravel::test]
async fn should_disable_boolean_fields_when_set_to_zero_on_update(app: Application) -> laravel::Result<()> {
    let mut attribute = create!(Attribute::factory() {
        r#type: "text",
        is_required: true,
        is_unique: true,
        is_visible_on_front: true,
        is_comparable: true,
    })
    .await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.attributes.update", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": attribute.code,
            "admin_name": attribute.admin_name,
            "type": attribute.r#type,
            "is_required": 0,
            "is_unique": 0,
            "is_visible_on_front": 0,
            "is_comparable": 0,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    attribute.refresh().await?;

    assert!(!attribute.is_required);
    assert!(!attribute.is_unique);
    assert!(!attribute.is_visible_on_front);
    assert!(!attribute.is_comparable);
    Ok(())
}

#[laravel::test]
async fn should_allow_updating_an_attribute_with_its_own_code(app: Application) -> laravel::Result<()> {
    let attribute = create!(Attribute::factory() { r#type: "text" }).await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.attributes.update", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": attribute.code,
            "admin_name": attribute.admin_name,
            "type": attribute.r#type,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_code_conflicts_with_another_attribute_on_update(
    app: Application,
) -> laravel::Result<()> {
    let attribute_a = Attribute::factory().create().await?;
    let attribute_b = Attribute::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.catalog.attributes.update",
        vec![attribute_b.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "code": attribute_a.code,
        "admin_name": "Conflict",
        "type": attribute_b.r#type,
    }))
    .await
    .assert_unprocessable()
    .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_for_invalid_boolean_default_value_on_update(app: Application) -> laravel::Result<()> {
    let attribute = create!(Attribute::factory() { r#type: "boolean" }).await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.attributes.update", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": attribute.code,
            "admin_name": attribute.admin_name,
            "type": "boolean",
            "default_value": 9,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["default_value"]);
    Ok(())
}

/// `it('should dispatch update events for a [type] attribute')`.
async fn dispatch_update_events_for_a_type_attribute(app: &Application, r#type: &str) -> laravel::Result<()> {
    let events = event::fake();

    let attribute = create!(Attribute::factory() { r#type: r#type }).await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.attributes.update", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": attribute.code,
            "admin_name": "Updated",
            "type": attribute.r#type,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    events.assert_dispatched::<AttributeUpdating>();
    events.assert_dispatched::<AttributeUpdated>();
    Ok(())
}

with_dataset! { dispatch_update_events_for_a_type_attribute:
    should_dispatch_update_events_for_a_type_attribute__dataset_text => "text",
    should_dispatch_update_events_for_a_type_attribute__dataset_textarea => "textarea",
    should_dispatch_update_events_for_a_type_attribute__dataset_price => "price",
    should_dispatch_update_events_for_a_type_attribute__dataset_boolean => "boolean",
    should_dispatch_update_events_for_a_type_attribute__dataset_select => "select",
    should_dispatch_update_events_for_a_type_attribute__dataset_multiselect => "multiselect",
    should_dispatch_update_events_for_a_type_attribute__dataset_date => "date",
    should_dispatch_update_events_for_a_type_attribute__dataset_datetime => "datetime",
    should_dispatch_update_events_for_a_type_attribute__dataset_image => "image",
    should_dispatch_update_events_for_a_type_attribute__dataset_file => "file",
    should_dispatch_update_events_for_a_type_attribute__dataset_checkbox => "checkbox",
}

#[laravel::test]
async fn should_show_an_image_swatch_that_is_not_an_image_on_the_page_it_returns_to_on_update(
    app: Application,
) -> laravel::Result<()> {
    let attribute = create!(Attribute::factory() {
        r#type: "select",
        swatch_type: "image",
    })
    .await?;

    let admin = login_as_admin().await?;

    // `UploadedFile::fake()->image('swatch.php')`: a 10x10 PNG named `swatch.php`.
    app.put(route_with("admin.catalog.attributes.update", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .from(&route_with("admin.catalog.attributes.edit", vec![attribute.id.into()]))
        .attach(
            "options[option_0][swatch_value]",
            Attachment::fake_image("swatch.png", 10, 10).named("swatch.php"),
        )
        .form(form_fields(json!({
            "code": attribute.code,
            "admin_name": attribute.admin_name,
            "type": "select",
        })))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_see("The Image Swatch field");
    Ok(())
}

// Destroy

#[laravel::test]
async fn should_delete_a_user_defined_attribute(app: Application) -> laravel::Result<()> {
    let attribute = create!(Attribute::factory() { is_user_defined: true }).await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with("admin.catalog.attributes.delete", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.attributes.delete-success", &[]));

    app.assert_database_missing("attributes", json!({ "id": attribute.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_not_delete_a_system_attribute(app: Application) -> laravel::Result<()> {
    let attribute = create!(Attribute::factory() { is_user_defined: false }).await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with("admin.catalog.attributes.delete", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_bad_request();
    assert_see_text(
        &response,
        &trans("admin::app.catalog.attributes.user-define-error", &[]),
    );

    app.assert_database_has("attributes", json!({ "id": attribute.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_return_404_when_deleting_a_non_existent_attribute(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.delete(route_with("admin.catalog.attributes.delete", vec![99999.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_not_found();
    Ok(())
}

/// `it('should dispatch delete events for a [type] attribute')`.
async fn dispatch_delete_events_for_a_type_attribute(app: &Application, r#type: &str) -> laravel::Result<()> {
    let events = event::fake();

    let attribute = create!(Attribute::factory() {
        r#type: r#type,
        is_user_defined: true,
    })
    .await?;

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.catalog.attributes.delete", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    events.assert_dispatched::<AttributeDeleting>();
    events.assert_dispatched::<AttributeDeleted>();
    Ok(())
}

with_dataset! { dispatch_delete_events_for_a_type_attribute:
    should_dispatch_delete_events_for_a_type_attribute__dataset_text => "text",
    should_dispatch_delete_events_for_a_type_attribute__dataset_textarea => "textarea",
    should_dispatch_delete_events_for_a_type_attribute__dataset_price => "price",
    should_dispatch_delete_events_for_a_type_attribute__dataset_boolean => "boolean",
    should_dispatch_delete_events_for_a_type_attribute__dataset_select => "select",
    should_dispatch_delete_events_for_a_type_attribute__dataset_multiselect => "multiselect",
    should_dispatch_delete_events_for_a_type_attribute__dataset_date => "date",
    should_dispatch_delete_events_for_a_type_attribute__dataset_datetime => "datetime",
    should_dispatch_delete_events_for_a_type_attribute__dataset_image => "image",
    should_dispatch_delete_events_for_a_type_attribute__dataset_file => "file",
    should_dispatch_delete_events_for_a_type_attribute__dataset_checkbox => "checkbox",
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_user_defined_attributes(app: Application) -> laravel::Result<()> {
    let attributes = Attribute::factory()
        .count(3)
        .state(|attribute, _| attribute.is_user_defined(true))
        .create()
        .await?;

    let admin = login_as_admin().await?;

    let ids: Vec<u32> = attributes.iter().map(|attribute| attribute.id).collect();

    let response = app
        .post(route("admin.catalog.attributes.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": ids }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.catalog.attributes.index.datagrid.mass-delete-success", &[]),
    );

    for attribute in &attributes {
        app.assert_database_missing("attributes", json!({ "id": attribute.id }))
            .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_reject_mass_delete_when_any_attribute_is_not_user_defined(app: Application) -> laravel::Result<()> {
    let user_defined = create!(Attribute::factory() { is_user_defined: true }).await?;
    let system = create!(Attribute::factory() { is_user_defined: false }).await?;

    let admin = login_as_admin().await?;

    let response = app
        .post(route("admin.catalog.attributes.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": [user_defined.id, system.id] }))
        .await;

    response.assert_unprocessable();
    assert_see_text(&response, &trans("admin::app.catalog.attributes.delete-failed", &[]));

    app.assert_database_has("attributes", json!({ "id": user_defined.id }))
        .await;
    app.assert_database_has("attributes", json!({ "id": system.id })).await;
    Ok(())
}

#[laravel::test]
async fn should_fail_mass_delete_validation_when_indices_are_missing(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.attributes.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["indices"]);
    Ok(())
}

// Attribute Options

#[laravel::test]
async fn should_return_attribute_options_sorted_by_sort_order(app: Application) -> laravel::Result<()> {
    let attribute = create!(Attribute::factory() { r#type: "select" }).await?;

    let _option_b = create!(AttributeOption::factory() {
        attribute_id: attribute.id,
        admin_name: "Option B",
        sort_order: 2,
    })
    .await?;

    let _option_a = create!(AttributeOption::factory() {
        attribute_id: attribute.id,
        admin_name: "Option A",
        sort_order: 1,
    })
    .await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.catalog.attributes.options",
        vec![attribute.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_count(2)
    .assert_json_path("0.admin_name", "Option A")
    .assert_json_path("1.admin_name", "Option B");
    Ok(())
}

#[laravel::test]
async fn should_return_empty_array_for_attribute_without_options(app: Application) -> laravel::Result<()> {
    let attribute = create!(Attribute::factory() { r#type: "text" }).await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.catalog.attributes.options",
        vec![attribute.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_count(0);
    Ok(())
}

#[laravel::test]
async fn should_link_an_image_swatch_option_to_its_stored_file_rather_than_to_an_image_cache_template(
    app: Application,
) -> laravel::Result<()> {
    let attribute = create!(Attribute::factory() {
        r#type: "select",
        swatch_type: "image",
    })
    .await?;

    let option = create!(AttributeOption::factory() {
        attribute_id: attribute.id,
        admin_name: "Red",
        sort_order: 1,
        swatch_value: "attribute-options/red.png",
    })
    .await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.catalog.attributes.options",
        vec![attribute.id.into()],
    ))
    .with_session(admin_session(&admin))
    .header("accept", "application/json")
    .await
    .assert_ok()
    .assert_json_path("0.id", option.id)
    .assert_json_path("0.swatch_value_url", storage::url("attribute-options/red.png").await?);
    Ok(())
}

// Regex Validation

/// `it('should refuse an attribute whose regex is not a usable pattern')`; `code` is
/// `'regex_'.substr(md5($pattern), 0, 8)`, worked out for each pattern.
async fn refuse_an_attribute_whose_regex_is_not_a_usable_pattern(
    app: &Application,
    (pattern, code): (&str, &str),
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "admin_name": "Regex Probe",
            "type": "text",
            "validation": "regex",
            "regex": pattern,
        }))
        .await
        .assert_invalid(&["regex"])
        .assert_unprocessable();
    Ok(())
}

with_dataset! { refuse_an_attribute_whose_regex_is_not_a_usable_pattern:
    should_refuse_an_attribute_whose_regex_is_not_a_usable_pattern__a_za_z0_9 => ("^[A-Za-z0-9]+$", "regex_9ca18158"),
    should_refuse_an_attribute_whose_regex_is_not_a_usable_pattern__unclosed => ("/[unclosed/", "regex_104ac381"),
    should_refuse_an_attribute_whose_regex_is_not_a_usable_pattern__not_a_pattern => ("not a pattern", "regex_93b4ec3e"),
    should_refuse_an_attribute_whose_regex_is_not_a_usable_pattern__a_za_z0_9_2 => ("#^[A-Za-z0-9]+$#", "regex_a4d41cf4"),
    should_refuse_an_attribute_whose_regex_is_not_a_usable_pattern__a_za_z0_9_3 => ("~^[A-Za-z0-9]+$~", "regex_23bb088a"),
    should_refuse_an_attribute_whose_regex_is_not_a_usable_pattern__a_za_z0_9_x => ("/^[A-Za-z0-9]+$/x", "regex_634da9de"),
    should_refuse_an_attribute_whose_regex_is_not_a_usable_pattern__empty => ("//", "regex_7bc0ee63"),
}

#[laravel::test]
async fn should_accept_an_attribute_whose_regex_is_a_usable_pattern(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = fake(|fake| lexify(fake, "regex_??????????"));

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "admin_name": "Regex Probe",
            "type": "text",
            "validation": "regex",
            "regex": "/^[A-Za-z0-9]+$/",
        }))
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    app.assert_database_has("attributes", json!({ "code": code, "regex": "/^[A-Za-z0-9]+$/" }))
        .await;
    Ok(())
}

/// `it('should keep an unusable regex out of the rules the product form is given')`.
async fn keep_an_unusable_regex_out_of_the_rules(_app: &Application, pattern: &str) -> laravel::Result<()> {
    let attribute = create!(Attribute::factory() {
        r#type: "text",
        validation: "regex",
        regex: pattern,
    })
    .await?;

    let validations = attribute.validations();

    assert!(
        !validations.contains("regex"),
        "expected [{validations}] not to contain [regex]"
    );
    Ok(())
}

with_dataset! { keep_an_unusable_regex_out_of_the_rules:
    should_keep_an_unusable_regex_out_of_the_rules_the_product_form_is_given__a_za_z0_9 => "^[A-Za-z0-9]+$",
    should_keep_an_unusable_regex_out_of_the_rules_the_product_form_is_given__a_za_z0_9_2 => "#^[A-Za-z0-9]+$#",
    should_keep_an_unusable_regex_out_of_the_rules_the_product_form_is_given__a_za_z0_9_3 => "~^[A-Za-z0-9]+$~",
    should_keep_an_unusable_regex_out_of_the_rules_the_product_form_is_given__a_za_z0_9_x => "/^[A-Za-z0-9]+$/x",
    should_keep_an_unusable_regex_out_of_the_rules_the_product_form_is_given__empty => "//",
}

#[laravel::test]
async fn should_write_a_usable_regex_into_the_rules_the_product_form_is_given(
    _app: Application,
) -> laravel::Result<()> {
    let attribute = create!(Attribute::factory() {
        r#type: "text",
        validation: "regex",
        regex: "/^[A-Za-z0-9]+$/",
    })
    .await?;

    let validations = attribute.validations();

    assert!(
        validations.contains("regex: /^[A-Za-z0-9]+$/"),
        "expected [{validations}] to contain [regex: /^[A-Za-z0-9]+$/]"
    );
    Ok(())
}
