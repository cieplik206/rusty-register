//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/ChannelWithoutAdminLocaleTest.php`.

use app::data_transfer::{import, importers};
use app::models::attribute::Attribute;
use app::models::core::{Channel, Locale};
use app::models::data_transfer::{Import, ImportBatch};
use app::models::product::ProductFlat;
use app::support::core;
use app::support::routes::Param;
use app::support::translator;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::product::{create_simple_product, default_channel};
use crate::support::{admin_session, assert_model_wise, fake, login_as_admin, route, route_with};

/// The `beforeEach`: the default channel carries only a new locale, which is also its default, so
/// it lacks the admin locale.
struct ChannelWithoutAdminLocale {
    channel: Channel,
    channel_locale: Locale,
}

async fn before_each() -> laravel::Result<ChannelWithoutAdminLocale> {
    let channel_locale = Locale::factory().create().await?;

    let mut channel = default_channel().await?;

    channel.locales().sync([channel_locale.id]).await?;

    update!(channel {
        default_locale_id: channel_locale.id,
    })
    .await?;

    // `CacheGeneration::bump(ChannelRepository::class)`: the channels are read again.
    let core = core::refresh().await?;

    // `core()->setDefaultChannel($channel)` and `core()->setCurrentChannel($channel)`.
    core.set_current_channel(channel.id);

    Ok(ChannelWithoutAdminLocale {
        channel,
        channel_locale,
    })
}

// Channel Without The Admin Locale

#[laravel::test]
async fn should_open_the_product_edit_page_in_the_channel_locale_when_the_channel_lacks_the_admin_locale(
    app: Application,
) -> laravel::Result<()> {
    let setup = before_each().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    // The form posts the locale the page is edited in, which the page hands the screen.
    assert_eq!(
        crate::support::page_props(&response)["editLocale"]["code"],
        json!(setup.channel_locale.code),
        "the edit page posts the locale {}",
        setup.channel_locale.code
    );
    crate::support::assert_screen_source_contains(
        "Admin/Catalog/Products/Edit",
        "name=\"locale\"\n                                    :value=\"($page.props.editLocale)?.code\"",
    );
    Ok(())
}

#[laravel::test]
async fn should_save_product_content_in_the_channel_locale_and_list_the_product_in_the_admin_grid_when_the_channel_lack_6fe2bb0d(
    app: Application,
) -> laravel::Result<()> {
    let setup = before_each().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    let (url_key, short_description, description, name, price, weight) = fake(|fake| {
        (
            fake.unique().slug(),
            fake.sentence(),
            fake.paragraph(),
            fake.words(3),
            (fake.float(1.0..1000.0) * 100.0).round() / 100.0,
            fake.number(0..=100u32),
        )
    });

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "sku": product.sku,
            "url_key": url_key,
            "short_description": short_description,
            "description": description,
            "name": name,
            "price": price,
            "weight": weight,
            "channel": setup.channel.code,
            "locale": translator::locale(),
        }))
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    let name_attribute_id = Attribute::query()
        .filter(Attribute::code.eq("name"))
        .pluck(Attribute::id)
        .await?
        .into_iter()
        .next();

    assert_model_wise(
        &app,
        &[(
            "product_attribute_values",
            json!({
                "product_id": product.id,
                "attribute_id": name_attribute_id,
                "locale": setup.channel_locale.code,
                "text_value": name,
            }),
        )],
    )
    .await;

    let response = app
        .get(route_with(
            "admin.catalog.products.index",
            vec![Param::Named(
                "filters[product_id][0]".to_owned(),
                product.id.to_string(),
            )],
        ))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .header("X-Requested-With", "XMLHttpRequest")
        .await;

    response.assert_ok();

    let records = response.json()["records"].clone();

    let record = records
        .as_array()
        .into_iter()
        .flatten()
        .find(|record| record["product_id"] == json!(product.id));

    let record = record.expect("the grid lists the product");
    assert_eq!(record["name"], Value::String(name));
    Ok(())
}

#[laravel::test]
async fn should_write_the_admin_locale_flat_row_when_indexing_imported_products_on_a_channel_that_lacks_it(
    app: Application,
) -> laravel::Result<()> {
    let setup = before_each().await?;

    let product = create_simple_product(json!({})).await?;

    ProductFlat::query()
        .filter(ProductFlat::product_id.eq(product.id))
        .filter(ProductFlat::locale.eq(translator::locale()))
        .delete()
        .await?;

    let import = create!(Import {
        r#type: "products",
        action: import::ACTION_APPEND,
        validation_strategy: import::VALIDATION_STRATEGY_SKIP_ERRORS,
        field_separator: ",",
        file_path: "imports/products.csv",
    })
    .await?;

    let batch = create!(ImportBatch {
        import_id: import.id,
        state: import::STATE_LINKED,
        data: json!([{ "sku": product.sku }]),
    })
    .await?;

    importers::product::index_data(&import, &batch).await?;

    assert_model_wise(
        &app,
        &[(
            "product_flat",
            json!({
                "product_id": product.id,
                "channel": setup.channel.code,
                "locale": translator::locale(),
                "sku": product.sku,
            }),
        )],
    )
    .await;
    Ok(())
}
