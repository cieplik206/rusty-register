//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/ProductTest.php`.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use app::events::{ProductCreated, ProductCreating, ProductDeleted, ProductDeleting, ProductUpdated};
use app::models::booking_product::{BookingProduct, BookingProductDefaultSlot};
use app::models::core::Channel;
use app::models::product::{
    Product, ProductCustomizableOption, ProductCustomizableOptionPrice, ProductCustomizableOptionTranslation,
    ProductDownloadableLink, ProductDownloadableLinkTranslation, ProductDownloadableSample, ProductFlat,
};
use app::product::search::{ADMIN_MODE_KEY, ENABLED_KEY, ENGINE_KEY, SearchEngine};
use app::support::core;
use app::support::core::config::is_truthy;
use app::support::core::elastic_search::ElasticSearch;
use app::support::routes::Param;
use app::support::translator::{self, trans};
use laravel::event;
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::product::{
    create_downloadable_product, create_simple_product, decimal, default_channel, default_channel_code,
};
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with, set_config};

/// `useDatabaseSearchEngine()`: pins the catalog search engine to the database, so a listing
/// assertion does not depend on how soon Elasticsearch refreshes a product it has just indexed.
async fn use_database_search_engine() -> laravel::Result<()> {
    // `setConfig` reloads the core snapshot, which `CacheGeneration::bump(CoreConfigRepository)` does in PHP.
    set_config(&[
        (ENABLED_KEY, json!("0")),
        (ENGINE_KEY, json!(SearchEngine::Database.value())),
    ])
    .await
}

/// `useElasticSearchAdminGrid()`: answers the admin product grid from Elasticsearch.
async fn use_elastic_search_admin_grid() -> laravel::Result<()> {
    set_config(&[
        (ENABLED_KEY, json!("1")),
        (ENGINE_KEY, json!(SearchEngine::Elastic.value())),
        (ADMIN_MODE_KEY, json!(SearchEngine::Elastic.value())),
    ])
    .await
}

/// `route('admin.catalog.products.index', ['filters' => [...]])`: the grid filtered by each
/// column to the given values.
fn grid_url(filters: &[(&str, String)]) -> String {
    route_with(
        "admin.catalog.products.index",
        filters
            .iter()
            .map(|(column, value)| Param::Named(format!("filters[{column}][0]"), value.clone()))
            .collect(),
    )
}

/// `Product::query()->max('id') + 1`: an id no product has.
async fn missing_product_id() -> laravel::Result<u32> {
    Ok(Product::query().max(Product::id).await?.unwrap_or(0) + 1)
}

/// `Product::query()->latest('id')->first()`.
async fn latest_product() -> laravel::Result<Product> {
    Product::query()
        .order_by(Product::id.desc())
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("There is no product."))
}

/// `(bool) ProductFlat::query()->where('product_id', $id)->value('status')`.
async fn flat_status(product_id: u32) -> laravel::Result<bool> {
    Ok(ProductFlat::query()
        .filter(ProductFlat::product_id.eq(product_id))
        .first()
        .await?
        .and_then(|flat| flat.status)
        .unwrap_or(false))
}

/// `$product->downloadable_links->pluck('title')`: each link's title in the current locale.
async fn downloadable_link_titles(product_id: u32) -> laravel::Result<Vec<Option<String>>> {
    let mut titles = Vec::new();

    for link in ProductDownloadableLink::query()
        .filter(ProductDownloadableLink::product_id.eq(product_id))
        .order_by(ProductDownloadableLink::id)
        .get()
        .await?
    {
        let title = ProductDownloadableLinkTranslation::query()
            .filter(ProductDownloadableLinkTranslation::product_downloadable_link_id.eq(link.id))
            .filter(ProductDownloadableLinkTranslation::locale.eq(translator::locale()))
            .first()
            .await?
            .and_then(|translation| translation.title);

        titles.push(title);
    }

    Ok(titles)
}

/// The Elasticsearch client `ElasticSearch::shouldReceive('search')->once()` stands in for: it
/// records the body it is asked and answers with the given hits.
struct FakeElasticSearch {
    response: Value,
    bodies: Mutex<Vec<Value>>,
}

impl ElasticSearch for FakeElasticSearch {
    fn search(&self, params: Value) -> Pin<Box<dyn Future<Output = laravel::Result<Value>> + Send + '_>> {
        Box::pin(async move {
            self.bodies
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(params["body"].clone());

            Ok(self.response.clone())
        })
    }
}

// Index

#[laravel::test]
async fn should_return_the_product_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.catalog.products.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.products.index.title", &[]));
    assert_see_text(&response, &trans("admin::app.catalog.products.index.create-btn", &[]));
    Ok(())
}

#[laravel::test]
async fn should_return_product_listing_via_datagrid(app: Application) -> laravel::Result<()> {
    use_database_search_engine().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.get(grid_url(&[("product_id", product.id.to_string())]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .header("X-Requested-With", "XMLHttpRequest")
        .await
        .assert_ok()
        .assert_json_count_at("records", 1)
        .assert_json_path("records.0.product_id", product.id)
        .assert_json_path("records.0.sku", product.sku.clone());
    Ok(())
}

#[laravel::test]
async fn should_list_a_product_carried_by_several_channels_only_once(app: Application) -> laravel::Result<()> {
    use_database_search_engine().await?;

    let product = create_simple_product(json!({})).await?;

    let channel = Channel::factory().create().await?;

    // `CacheGeneration::bump(ChannelRepository::class)`: the channels are read again.
    core::refresh().await?;

    product
        .channels()
        .sync([default_channel().await?.id, channel.id])
        .await?;

    ProductUpdated {
        product: product.clone(),
    }
    .dispatch()
    .await?;

    assert_eq!(
        ProductFlat::query()
            .filter(ProductFlat::product_id.eq(product.id))
            .filter(ProductFlat::locale.eq(translator::locale()))
            .count()
            .await?,
        2
    );

    let admin = login_as_admin().await?;

    app.get(grid_url(&[("product_id", product.id.to_string())]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .header("X-Requested-With", "XMLHttpRequest")
        .await
        .assert_ok()
        .assert_json_count_at("records", 1)
        .assert_json_path("meta.total", 1)
        .assert_json_path("records.0.product_id", product.id);
    Ok(())
}

#[laravel::test]
async fn should_list_a_product_once_on_the_channel_it_is_filtered_to(app: Application) -> laravel::Result<()> {
    use_database_search_engine().await?;

    let product = create_simple_product(json!({})).await?;

    let channel = Channel::factory().create().await?;

    core::refresh().await?;

    product
        .channels()
        .sync([default_channel().await?.id, channel.id])
        .await?;

    ProductUpdated {
        product: product.clone(),
    }
    .dispatch()
    .await?;

    let admin = login_as_admin().await?;

    app.get(grid_url(&[
        ("product_id", product.id.to_string()),
        ("channel", channel.code.clone()),
    ]))
    .with_session(admin_session(&admin))
    .header("accept", "application/json")
    .header("X-Requested-With", "XMLHttpRequest")
    .await
    .assert_ok()
    .assert_json_count_at("records", 1)
    .assert_json_path("records.0.product_id", product.id)
    .assert_json_path("records.0.channel", channel.code.clone());
    Ok(())
}

#[laravel::test]
async fn should_page_the_product_grid_in_elasticsearch_listing_each_product_once_in_the_order_it_returned(
    app: Application,
) -> laravel::Result<()> {
    let _queue = queue::fake();

    let first = create_simple_product(json!({})).await?;

    let second = create_simple_product(json!({})).await?;

    let channel = Channel::factory().create().await?;

    core::refresh().await?;

    second
        .channels()
        .sync([default_channel().await?.id, channel.id])
        .await?;

    ProductUpdated {
        product: second.clone(),
    }
    .dispatch()
    .await?;

    use_elastic_search_admin_grid().await?;

    let elastic_search = Arc::new(FakeElasticSearch {
        response: json!({
            "hits": { "hits": [{ "_id": second.id.to_string() }, { "_id": first.id.to_string() }] },
            "aggregations": { "total": { "value": 2 } },
        }),
        bodies: Mutex::new(Vec::new()),
    });

    app.swap_as(Arc::clone(&elastic_search) as Arc<dyn ElasticSearch>);

    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.catalog.products.index"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .header("X-Requested-With", "XMLHttpRequest")
        .await;

    response.assert_ok().assert_json_path("meta.total", 2);

    let records = response.json()["records"].as_array().cloned().unwrap_or_default();

    let bodies = elastic_search
        .bodies
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();

    assert_eq!(bodies.len(), 1, "ElasticSearch::search is called once");

    let body = &bodies[0];

    assert_eq!(
        records
            .iter()
            .map(|record| record["product_id"].clone())
            .collect::<Vec<_>>(),
        vec![json!(second.id), json!(first.id)]
    );
    assert_eq!(body["collapse"], json!({ "field": "id" }));
    assert_eq!(body["aggs"]["total"]["cardinality"]["field"], json!("id"));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_product_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.catalog.products.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store — All Product Types

/// `it('should store a [type] product and redirect to edit')`, for one row of `product_types`.
async fn store_a_product_and_redirect_to_edit(app: Application, r#type: &str) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let sku = fake(|fake| fake.uuid().to_string());

    let response = app
        .post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "type": r#type,
            "attribute_family_id": 1,
            "sku": sku,
        }))
        .await;

    response.assert_ok();

    if r#type == "configurable" {
        response.assert_json_structure(json!({ "data": ["attributes"] }));

        app.assert_database_missing("products", json!({ "sku": sku })).await;

        return Ok(());
    }

    response.assert_json_structure(json!({ "data": ["redirect_url"] }));

    app.assert_database_has("products", json!({ "sku": sku, "type": r#type }))
        .await;
    Ok(())
}

macro_rules! store_a_product_and_redirect_to_edit {
    ($($name:ident => $type:literal),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(app: Application) -> laravel::Result<()> {
                store_a_product_and_redirect_to_edit(app, $type).await
            }
        )+
    };
}

store_a_product_and_redirect_to_edit! {
    should_store_a_type_product_and_redirect_to_edit__dataset_simple => "simple",
    should_store_a_type_product_and_redirect_to_edit__dataset_virtual => "virtual",
    should_store_a_type_product_and_redirect_to_edit__dataset_configurable => "configurable",
    should_store_a_type_product_and_redirect_to_edit__dataset_downloadable => "downloadable",
    should_store_a_type_product_and_redirect_to_edit__dataset_grouped => "grouped",
    should_store_a_type_product_and_redirect_to_edit__dataset_bundle => "bundle",
    should_store_a_type_product_and_redirect_to_edit__dataset_booking => "booking",
}

// Store — Validation

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["type"])
        .assert_invalid(&["attribute_family_id"])
        .assert_invalid(&["sku"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_sku_already_exists(app: Application) -> laravel::Result<()> {
    let existing = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "type": "simple",
            "attribute_family_id": 1,
            "sku": existing.sku,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["sku"]);
    Ok(())
}

// Store — Events

/// `it('should dispatch create events when storing a [type] product')`, for one row of
/// `product_types`.
async fn dispatch_create_events_when_storing_a_product(app: Application, r#type: &str) -> laravel::Result<()> {
    let events = event::fake();

    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "type": r#type,
            "attribute_family_id": 1,
            "sku": fake(|fake| fake.uuid().to_string()),
        }))
        .await
        .assert_ok();

    if r#type == "configurable" {
        events.assert_not_dispatched::<ProductCreating>();
        events.assert_not_dispatched::<ProductCreated>();

        return Ok(());
    }

    events.assert_dispatched::<ProductCreating>();
    events.assert_dispatched::<ProductCreated>();
    Ok(())
}

macro_rules! dispatch_create_events_when_storing_a_product {
    ($($name:ident => $type:literal),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(app: Application) -> laravel::Result<()> {
                dispatch_create_events_when_storing_a_product(app, $type).await
            }
        )+
    };
}

dispatch_create_events_when_storing_a_product! {
    should_dispatch_create_events_when_storing_a_type_product__dataset_simple => "simple",
    should_dispatch_create_events_when_storing_a_type_product__dataset_virtual => "virtual",
    should_dispatch_create_events_when_storing_a_type_product__dataset_configurable => "configurable",
    should_dispatch_create_events_when_storing_a_type_product__dataset_downloadable => "downloadable",
    should_dispatch_create_events_when_storing_a_type_product__dataset_grouped => "grouped",
    should_dispatch_create_events_when_storing_a_type_product__dataset_bundle => "bundle",
    should_dispatch_create_events_when_storing_a_type_product__dataset_booking => "booking",
}

// Edit

#[laravel::test]
async fn should_return_the_edit_page_of_a_product(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.products.edit.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_render_column_1_attribute_groups_before_column_2_on_the_edit_page(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    crate::support::assert_screen_source_in_order(
        "Admin/Catalog/Products/Edit",
        &["flex-1 max-xl:flex-auto", "w-90 max-w-full"],
    );
    Ok(())
}

#[laravel::test]
async fn should_return_404_for_a_non_existent_product_edit_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.catalog.products.edit",
        vec![missing_product_id().await?.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_not_found();
    Ok(())
}

// Update — Validation

#[laravel::test]
async fn should_refuse_a_name_or_product_number_longer_than_the_product_listing_holds_rather_than_fail_to_save(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let name = product.attribute_value("name").await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "sku": product.sku,
            "url_key": product.attribute_value("url_key").await?,
            "name": "a".repeat(256),
            "product_number": "1".repeat(256),
            "channel": default_channel_code().await?,
            "locale": translator::locale(),
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["product_number"]);

    let product = Product::find_or_fail(product.id).await?;

    assert_eq!(product.attribute_value("name").await?, name);
    Ok(())
}

// Copy

#[laravel::test]
async fn should_copy_an_existing_product(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.catalog.products.copy", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("message", trans("admin::app.catalog.products.product-copied", &[]));

    let copied_product = latest_product().await?;

    assert_ne!(copied_product.id, product.id);
    assert!(
        copied_product.sku.starts_with("temporary-sku-"),
        "expected [{}] to start with [temporary-sku-]",
        copied_product.sku
    );
    Ok(())
}

#[laravel::test]
async fn should_copy_the_existing_product_with_customizable_options(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    // `$product->customizable_options()->create([...])`: the label is translated, so it is stored
    // in the current locale's translation.
    let customizable_option = create!(ProductCustomizableOption {
        product_id: product.id,
        r#type: "select",
        is_required: true,
        sort_order: 1,
    })
    .await?;

    create!(ProductCustomizableOptionTranslation {
        product_customizable_option_id: customizable_option.id,
        locale: translator::locale(),
        label: "Test Option Label",
    })
    .await?;

    create!(ProductCustomizableOptionPrice {
        product_customizable_option_id: customizable_option.id,
        label: "Test Value Label",
        price: decimal(10.00),
        sort_order: 1,
    })
    .await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.catalog.products.copy", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("message", trans("admin::app.catalog.products.product-copied", &[]));

    let copied_product = latest_product().await?;

    let copied_options = ProductCustomizableOption::query()
        .filter(ProductCustomizableOption::product_id.eq(copied_product.id))
        .order_by(ProductCustomizableOption::sort_order)
        .get()
        .await?;

    assert_eq!(copied_options.len(), 1);

    let copied_customizable_option = &copied_options[0];

    let copied_label = ProductCustomizableOptionTranslation::query()
        .filter(ProductCustomizableOptionTranslation::product_customizable_option_id.eq(copied_customizable_option.id))
        .filter(ProductCustomizableOptionTranslation::locale.eq(translator::locale()))
        .first()
        .await?
        .and_then(|translation| translation.label);

    let copied_prices = ProductCustomizableOptionPrice::query()
        .filter(ProductCustomizableOptionPrice::product_customizable_option_id.eq(copied_customizable_option.id))
        .order_by(ProductCustomizableOptionPrice::sort_order)
        .get()
        .await?;

    assert_eq!(copied_customizable_option.r#type, "select");
    assert!(copied_customizable_option.is_required);
    assert_eq!(copied_label.as_deref(), Some("Test Option Label"));
    assert_eq!(copied_prices.len(), 1);

    let copied_price = &copied_prices[0];

    assert_eq!(copied_price.label.as_deref(), Some("Test Value Label"));
    assert_eq!(copied_price.price, decimal(10.00));
    Ok(())
}

#[laravel::test]
async fn should_copy_the_download_links_and_samples_of_a_downloadable_product(app: Application) -> laravel::Result<()> {
    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    create!(ProductDownloadableSample {
        product_id: product.id,
        r#type: "url",
        url: "https://example.com/sample.pdf",
        sort_order: 1,
    })
    .await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.catalog.products.copy", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    let copied_product = latest_product().await?;

    let links = |product_id: u32| {
        ProductDownloadableLink::query()
            .filter(ProductDownloadableLink::product_id.eq(product_id))
            .count()
    };
    let samples = |product_id: u32| {
        ProductDownloadableSample::query()
            .filter(ProductDownloadableSample::product_id.eq(product_id))
            .count()
    };

    assert_eq!(links(copied_product.id).await?, links(product.id).await?);
    assert_eq!(samples(copied_product.id).await?, samples(product.id).await?);
    assert_eq!(
        downloadable_link_titles(copied_product.id).await?,
        downloadable_link_titles(product.id).await?
    );
    Ok(())
}

#[laravel::test]
async fn should_copy_the_booking_settings_of_a_booking_product(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    laravel::model::update!(Product::query().filter(Product::id.eq(product.id)) { r#type: "booking" }).await?;

    let product = Product::find_or_fail(product.id).await?;

    let booking_product = create!(BookingProduct {
        r#type: "default",
        qty: 5,
        location: "Studio One",
        show_location: true,
        product_id: product.id,
    })
    .await?;

    let default_slot = create!(BookingProductDefaultSlot {
        booking_product_id: booking_product.id,
        booking_type: "many",
        duration: 60,
        break_time: 15,
        slots: json!([{ "day": 0, "from": "09:00", "to": "17:00" }]),
    })
    .await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.catalog.products.copy", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    let copied_booking = BookingProduct::query()
        .filter(BookingProduct::product_id.eq(latest_product().await?.id))
        .first()
        .await?;

    let copied_booking = copied_booking.expect("the copy has booking settings");

    let copied_slot = BookingProductDefaultSlot::query()
        .filter(BookingProductDefaultSlot::booking_product_id.eq(copied_booking.id))
        .first()
        .await?;

    assert_eq!(copied_booking.r#type, "default");
    assert_eq!(copied_booking.location.as_deref(), Some("Studio One"));
    let copied_slot = copied_slot.expect("the copy has a default slot");

    assert_eq!(copied_slot.duration, Some(60));
    assert_eq!(copied_slot.slots, default_slot.slots);
    Ok(())
}

// Destroy

#[laravel::test]
async fn should_delete_a_product(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.catalog.products.delete", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("message", trans("admin::app.catalog.products.delete-success", &[]));

    app.assert_database_missing("products", json!({ "id": product.id }))
        .await;

    app.assert_database_missing("product_flat", json!({ "product_id": product.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_return_error_when_deleting_a_non_existent_product(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.delete(route_with(
        "admin.catalog.products.delete",
        vec![missing_product_id().await?.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_server_error()
    .assert_json_path("message", trans("admin::app.catalog.products.delete-failed", &[]));
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_deleting_a_product(app: Application) -> laravel::Result<()> {
    let events = event::fake();

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.catalog.products.delete", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    events.assert_dispatched::<ProductDeleting>();
    events.assert_dispatched::<ProductDeleted>();
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_products(app: Application) -> laravel::Result<()> {
    let products = vec![
        create_simple_product(json!({})).await?,
        create_simple_product(json!({})).await?,
    ];

    let survivor = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.products.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": products.iter().map(|product| product.id).collect::<Vec<_>>(),
        }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.catalog.products.index.datagrid.mass-delete-success", &[]),
        );

    for product in &products {
        app.assert_database_missing("products", json!({ "id": product.id }))
            .await;

        app.assert_database_missing("product_flat", json!({ "product_id": product.id }))
            .await;

        app.assert_database_missing("product_attribute_values", json!({ "product_id": product.id }))
            .await;
    }

    app.assert_database_has("products", json!({ "id": survivor.id })).await;
    Ok(())
}

#[laravel::test]
async fn should_skip_the_products_already_gone_in_a_mass_delete(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.products.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": [missing_product_id().await?, product.id],
        }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.catalog.products.index.datagrid.mass-delete-success", &[]),
        );

    app.assert_database_missing("products", json!({ "id": product.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_mass_delete_validation_when_indices_are_missing(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.products.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["indices"]);
    Ok(())
}

// Mass Update

#[laravel::test]
async fn should_mass_update_product_status_to_active(app: Application) -> laravel::Result<()> {
    let channel = default_channel_code().await?;

    let products = vec![
        create_simple_product(json!({ "status": { "boolean_value": false, "channel": channel } })).await?,
        create_simple_product(json!({ "status": { "boolean_value": false, "channel": channel } })).await?,
    ];

    for product in &products {
        assert!(!flat_status(product.id).await?);
    }

    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.products.mass_update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": products.iter().map(|product| product.id).collect::<Vec<_>>(),
            "value": 1,
        }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.catalog.products.index.datagrid.mass-update-success", &[]),
        );

    for product in &products {
        let fresh = Product::find_or_fail(product.id).await?;

        assert!(is_truthy(&fresh.attribute_value("status").await?));
        assert!(flat_status(product.id).await?);
    }
    Ok(())
}

#[laravel::test]
async fn should_mass_update_product_status_to_inactive(app: Application) -> laravel::Result<()> {
    let products = vec![
        create_simple_product(json!({})).await?,
        create_simple_product(json!({})).await?,
    ];

    let untouched = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.products.mass_update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": products.iter().map(|product| product.id).collect::<Vec<_>>(),
            "value": 0,
        }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.catalog.products.index.datagrid.mass-update-success", &[]),
        );

    for product in &products {
        let fresh = Product::find_or_fail(product.id).await?;

        assert!(!is_truthy(&fresh.attribute_value("status").await?));
        assert!(!flat_status(product.id).await?);
    }

    assert!(flat_status(untouched.id).await?);
    Ok(())
}

#[laravel::test]
async fn should_fail_mass_update_validation_when_indices_or_value_are_missing(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.catalog.products.mass_update"))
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
async fn should_search_products_by_name(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let name = product.attribute_value("name").await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.catalog.products.search",
        vec![Param::Named(
            "query".into(),
            name.as_str().unwrap_or_default().to_owned(),
        )],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("data.0.id", product.id)
    .assert_json_path("data.0.sku", product.sku.clone());
    Ok(())
}

#[laravel::test]
async fn should_return_empty_results_for_empty_search_query(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route("admin.catalog.products.search"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_path("data", json!([]));
    Ok(())
}
