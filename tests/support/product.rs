//! Port of `packages/Webkul/Product/tests/Concerns/ProductTestBench.php`: products of every type,
//! fully indexed, built from factories or through the admin catalog endpoints.

use std::collections::HashMap;
use std::sync::Arc;

use app::events::ProductUpdated;
use app::models::attribute::{Attribute, AttributeOption};
use app::models::core::Channel;
use app::models::product::{
    Product, ProductAttributeValue, ProductBundleOption, ProductBundleOptionProduct, ProductBundleOptionTranslation,
    ProductDownloadableLink, ProductDownloadableLinkTranslation, ProductGroupedProduct, ProductInventory,
};
use app::models::user::Admin;
use app::support::faker::numerify;
use app::support::{core, translator};
use laravel::model::{Faker, Model, create, update};
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use laravel::time::civil;
use serde_json::{Value, json};

use super::{admin_session, fake, login_as_admin, merge, route, route_with};

type AttributeValueCreate = <ProductAttributeValue as Model>::Create;

/// `$productAttributeCodes`: all attribute codes in the default attribute family.
pub const PRODUCT_ATTRIBUTE_CODES: [&str; 30] = [
    "sku",
    "name",
    "url_key",
    "tax_category_id",
    "new",
    "featured",
    "visible_individually",
    "status",
    "short_description",
    "description",
    "price",
    "cost",
    "special_price",
    "special_price_from",
    "special_price_to",
    "meta_title",
    "meta_keywords",
    "meta_description",
    "length",
    "width",
    "height",
    "weight",
    "color",
    "size",
    "brand",
    "guest_checkout",
    "product_number",
    "manage_stock",
    "allow_rma",
    "rma_rule_id",
];

/// `createProduct($type, $overrides)`: a fully indexed product of any type, with a value for every
/// attribute of the default family, its channel, and stock in the default inventory source when the
/// type keeps stock itself.
///
/// Each override is keyed by attribute code and holds the value's columns
/// (`{"price": {"float_value": 100}}`), or a scalar that becomes its `text_value`.
pub async fn create_product(r#type: &str, overrides: Value) -> laravel::Result<Product> {
    let attributes = get_attribute_map().await?;
    let attribute_map = Arc::clone(&attributes);
    let locale = translator::locale();
    let channel = default_channel().await?;
    let channel_code = channel.code.clone();
    let product_type = r#type.to_owned();

    let product = Product::factory()
        .state(move |product, _| product.r#type(product_type.clone()))
        .has(
            Product::attribute_values,
            ProductAttributeValue::factory()
                .count(PRODUCT_ATTRIBUTE_CODES.len())
                .sequence(move |value, fake, index| {
                    build_attribute_value(value, fake, index, &attribute_map, &locale, &channel_code, &overrides)
                }),
        )
        .create()
        .await?;

    sync_sku_attribute_value(&product, &attributes).await?;

    sync_unique_ids(&product).await?;

    product.channels().sync([channel.id]).await?;

    if matches!(r#type, "simple" | "virtual") {
        create!(ProductInventory::factory() {
            product_id: product.id,
            inventory_source_id: 1u32,
        })
        .await?;
    }

    ProductUpdated {
        product: product.clone(),
    }
    .dispatch()
    .await?;

    fresh(&product).await
}

/// `createSimpleProduct($overrides)`.
pub async fn create_simple_product(overrides: Value) -> laravel::Result<Product> {
    create_product("simple", overrides).await
}

/// `createVirtualProduct($overrides)`.
pub async fn create_virtual_product(overrides: Value) -> laravel::Result<Product> {
    create_product("virtual", overrides).await
}

/// `createConfigurableProduct($variantPrices)`: a configurable product whose variants are indexed
/// simple products at the given prices, with its variants loaded. PHP defaults to `[100, 200]`.
pub async fn create_configurable_product(variant_prices: &[f64]) -> laravel::Result<Product> {
    let channel = default_channel().await?;

    let parent = Product::factory().configurable().create().await?;
    parent.channels().sync([channel.id]).await?;

    for price in variant_prices {
        let mut variant = create_simple_product(json!({ "price": { "float_value": price } })).await?;
        update!(variant {
            parent_id: Some(parent.id)
        })
        .await?;
    }

    ProductUpdated {
        product: parent.clone(),
    }
    .dispatch()
    .await?;

    let mut parent = fresh(&parent).await?;
    // Keep the fixture in variant_prices order even when PostgreSQL changes its scan plan.
    parent
        .load(Product::variants.query(|variants| variants.order_by(Product::id)))
        .await?;

    Ok(parent)
}

/// `createGroupedProduct($associatedPrices)`: a grouped product whose associated products are
/// indexed simple products at the given prices, loaded in the order the prices were given. PHP
/// defaults to `[100, 200]`.
pub async fn create_grouped_product(associated_prices: &[f64]) -> laravel::Result<Product> {
    let channel = default_channel().await?;

    let parent = Product::factory().grouped().create().await?;
    parent.channels().sync([channel.id]).await?;

    for (sort_order, price) in associated_prices.iter().enumerate() {
        let simple = create_simple_product(json!({ "price": { "float_value": price } })).await?;

        create!(ProductGroupedProduct {
            product_id: parent.id,
            associated_product_id: simple.id,
            sort_order: sort_order as i32,
            qty: 1,
        })
        .await?;
    }

    ProductUpdated {
        product: parent.clone(),
    }
    .dispatch()
    .await?;

    let mut parent = fresh(&parent).await?;
    parent
        .load(Product::grouped_products.query(|grouped| grouped.order_by(ProductGroupedProduct::sort_order)))
        .await?;

    Ok(parent)
}

/// `createBundleProduct($optionProductPrices)`: a bundle product with one required select option
/// holding simple products at the given prices, the first of them the default, with its options
/// and their products loaded. PHP defaults to `[100, 200]`.
pub async fn create_bundle_product(option_product_prices: &[f64]) -> laravel::Result<Product> {
    let channel = default_channel().await?;
    let locale = translator::locale();

    let parent = Product::factory().bundle().create().await?;
    parent.channels().sync([channel.id]).await?;

    let option = create!(ProductBundleOption {
        product_id: parent.id,
        r#type: "select",
        is_required: true,
        sort_order: 0,
    })
    .await?;

    create!(ProductBundleOptionTranslation {
        product_bundle_option_id: option.id,
        locale: locale,
        label: "Select Option",
    })
    .await?;

    for (sort_order, price) in option_product_prices.iter().enumerate() {
        let simple = create_simple_product(json!({ "price": { "float_value": price } })).await?;

        create!(ProductBundleOptionProduct {
            product_bundle_option_id: option.id,
            product_id: simple.id,
            qty: 1,
            sort_order: sort_order as i32,
            is_default: sort_order == 0,
        })
        .await?;
    }

    ProductUpdated {
        product: parent.clone(),
    }
    .dispatch()
    .await?;

    let mut parent = fresh(&parent).await?;
    parent
        .load(Product::bundle_options.with(ProductBundleOption::bundle_option_products))
        .await?;

    Ok(parent)
}

/// `createDownloadableProduct($overrides, $linkPrices)`: a downloadable product with a URL link at
/// each of the given prices. PHP defaults the prices to `[10, 20]`.
pub async fn create_downloadable_product(overrides: Value, link_prices: &[f64]) -> laravel::Result<Product> {
    let product = create_product("downloadable", overrides).await?;

    for (i, price) in link_prices.iter().enumerate() {
        let link = create!(ProductDownloadableLink {
            product_id: product.id,
            price: decimal(*price),
            r#type: "url",
            url: format!("https://example.com/file{i}.pdf"),
            sort_order: i as i32,
            downloads: 0,
        })
        .await?;

        create!(ProductDownloadableLinkTranslation {
            product_downloadable_link_id: link.id,
            locale: translator::locale(),
            title: format!("Link {i}"),
        })
        .await?;
    }

    fresh(&product).await
}

/// `createProductOfType($type)`: a sellable product of the type, with the variants, links or
/// options the type needs.
pub async fn create_product_of_type(r#type: &str) -> laravel::Result<Product> {
    match r#type {
        "simple" => create_simple_product(json!({})).await,
        "virtual" => create_virtual_product(json!({})).await,
        "downloadable" => create_downloadable_product(json!({}), &[10.0, 20.0]).await,
        "configurable" => create_configurable_product(&[100.0, 200.0]).await,
        "grouped" => create_grouped_product(&[100.0, 200.0]).await,
        "bundle" => create_bundle_product(&[100.0, 200.0]).await,
        other => Err(laravel::Error::msg(format!("Unsupported product type: {other}"))),
    }
}

/// `setProductStock($product, $qty)`: the quantity in every inventory source the product has,
/// reindexed.
pub async fn set_product_stock(product: &Product, qty: i32) -> laravel::Result<Product> {
    update!(ProductInventory::query().filter(ProductInventory::product_id.eq(product.id)) { qty: qty }).await?;

    ProductUpdated {
        product: product.clone(),
    }
    .dispatch()
    .await?;

    fresh(product).await
}

/// `storeAndUpdateSimpleProduct($overrides)`: a simple product created through the admin store
/// and update endpoints.
pub async fn store_and_update_simple_product(app: &Application, overrides: Value) -> laravel::Result<Product> {
    let admin = login_as_admin().await?;
    let sku = fake(|fake| fake.uuid().to_string());

    let product = store_product(
        app,
        &admin,
        json!({ "type": "simple", "attribute_family_id": 1, "sku": sku }),
    )
    .await?;

    let data = merge(
        json!({
            "sku": sku,
            "url_key": fake(|fake| fake.unique().slug()),
            "name": "Test Simple Product",
            "short_description": "A short description for testing.",
            "description": "A full description paragraph for testing purposes.",
            "price": 299.99,
            "weight": 15,
            "product_number": fake(|fake| numerify(fake, "bagisto-#########")),
            "meta_title": "Test Meta Title",
            "meta_keywords": "test, simple, product",
            "meta_description": "Test meta description for SEO.",
            "channel": default_channel_code().await?,
            "locale": translator::locale(),
            "status": 1,
            "visible_individually": 1,
            "new": 1,
            "featured": 1,
            "guest_checkout": 1,
            "inventories": { "1": 100 },
        }),
        overrides,
    );

    update_product(app, &admin, &product, data).await
}

/// `storeAndUpdateVirtualProduct($overrides)`: a virtual product created through the admin store
/// and update endpoints, without weight or dimensions.
pub async fn store_and_update_virtual_product(app: &Application, overrides: Value) -> laravel::Result<Product> {
    let admin = login_as_admin().await?;
    let sku = fake(|fake| fake.uuid().to_string());

    let product = store_product(
        app,
        &admin,
        json!({ "type": "virtual", "attribute_family_id": 1, "sku": sku }),
    )
    .await?;

    let data = merge(
        json!({
            "sku": sku,
            "url_key": fake(|fake| fake.unique().slug()),
            "name": "Test Virtual Product",
            "short_description": "A short description for the virtual product.",
            "description": "A full description paragraph for the virtual product.",
            "price": 149.99,
            "product_number": fake(|fake| numerify(fake, "bagisto-#########")),
            "meta_title": "Virtual Meta Title",
            "meta_keywords": "virtual, test, product",
            "meta_description": "Virtual meta description for SEO.",
            "channel": default_channel_code().await?,
            "locale": translator::locale(),
            "status": 1,
            "visible_individually": 1,
            "new": 1,
            "featured": 1,
            "guest_checkout": 1,
            "inventories": { "1": 50 },
        }),
        overrides,
    );

    update_product(app, &admin, &product, data).await
}

/// `storeAndUpdateConfigurableProduct()`: a configurable product with four variants, from two
/// options each of the color and size super attributes, created through the admin store and update
/// endpoints.
pub async fn store_and_update_configurable_product(app: &Application) -> laravel::Result<Product> {
    let admin = login_as_admin().await?;
    let sku = fake(|fake| fake.uuid().to_string());

    let mut product = store_product(
        app,
        &admin,
        json!({
            "type": "configurable",
            "attribute_family_id": 1,
            "sku": sku,
            "super_attributes": {
                "color": super_attribute_option_ids("color", 2).await?,
                "size": super_attribute_option_ids("size", 2).await?,
            },
        }),
    )
    .await?;
    product.load(Product::variants).await?;

    let mut variants = serde_json::Map::new();

    for variant in Product::query()
        .filter(Product::parent_id.eq(product.id))
        .order_by(Product::id)
        .get()
        .await?
    {
        let (name, price, weight, qty) = fake(|fake| {
            (
                fake.words(3),
                (fake.float(10.0..=500.0) * 100.0).round() / 100.0,
                fake.number(1..=50),
                fake.number(10..=200),
            )
        });

        variants.insert(
            variant.id.to_string(),
            json!({
                "sku": variant.sku,
                "name": name,
                "price": price,
                "weight": weight,
                "status": 1,
                "inventories": { "1": qty },
            }),
        );
    }

    let data = json!({
        "sku": sku,
        "url_key": fake(|fake| fake.unique().slug()),
        "name": "Test Configurable Product",
        "short_description": "A short description for the configurable product.",
        "description": "A full description for the configurable product.",
        "channel": default_channel_code().await?,
        "locale": translator::locale(),
        "status": 1,
        "visible_individually": 1,
        "new": 1,
        "featured": 1,
        "guest_checkout": 1,
        "variants": variants,
    });

    update_product(app, &admin, &product, data).await
}

/// `storeAndUpdateGroupedProduct()`: a grouped product with two associated simple products,
/// created through the admin store and update endpoints.
pub async fn store_and_update_grouped_product(app: &Application) -> laravel::Result<Product> {
    let admin = login_as_admin().await?;
    let sku = fake(|fake| fake.uuid().to_string());

    let product = store_product(
        app,
        &admin,
        json!({ "type": "grouped", "attribute_family_id": 1, "sku": sku }),
    )
    .await?;

    let simple_a = create_simple_product(json!({})).await?;
    let simple_b = create_simple_product(json!({})).await?;

    let data = json!({
        "sku": sku,
        "url_key": fake(|fake| fake.unique().slug()),
        "name": "Test Grouped Product",
        "short_description": "A short description for the grouped product.",
        "description": "A full description for the grouped product.",
        "channel": default_channel_code().await?,
        "locale": translator::locale(),
        "status": 1,
        "visible_individually": 1,
        "new": 1,
        "featured": 1,
        "guest_checkout": 1,
        "links": {
            "link_0": {
                "associated_product_id": simple_a.id,
                "sort_order": 0,
                "qty": 5,
            },
            "link_1": {
                "associated_product_id": simple_b.id,
                "sort_order": 1,
                "qty": 10,
            },
        },
    });

    update_product(app, &admin, &product, data).await
}

/// `storeAndUpdateBundleProduct()`: a bundle product with one option holding two simple products,
/// created through the admin store and update endpoints.
pub async fn store_and_update_bundle_product(app: &Application) -> laravel::Result<Product> {
    let admin = login_as_admin().await?;
    let sku = fake(|fake| fake.uuid().to_string());
    let locale = translator::locale();

    let product = store_product(
        app,
        &admin,
        json!({ "type": "bundle", "attribute_family_id": 1, "sku": sku }),
    )
    .await?;

    let simple_a = create_simple_product(json!({})).await?;
    let simple_b = create_simple_product(json!({})).await?;

    let data = json!({
        "sku": sku,
        "url_key": fake(|fake| fake.unique().slug()),
        "name": "Test Bundle Product",
        "short_description": "A short description for the bundle product.",
        "description": "A full description for the bundle product.",
        "channel": default_channel_code().await?,
        "locale": locale,
        "status": 1,
        "visible_individually": 1,
        "new": 1,
        "featured": 1,
        "guest_checkout": 1,
        "bundle_options": {
            "option_0": {
                locale.clone(): { "label": "Select Color" },
                "type": "select",
                "is_required": "1",
                "sort_order": 0,
                "products": {
                    "product_0": {
                        "product_id": simple_a.id,
                        "qty": 1,
                        "sort_order": 0,
                        "is_default": 1,
                    },
                    "product_1": {
                        "product_id": simple_b.id,
                        "qty": 1,
                        "sort_order": 1,
                        "is_default": 0,
                    },
                },
            },
        },
    });

    update_product(app, &admin, &product, data).await
}

/// `storeAndUpdateDownloadableProduct($overrides)`: a downloadable product with two URL links and
/// one sample, created through the admin store and update endpoints.
pub async fn store_and_update_downloadable_product(app: &Application, overrides: Value) -> laravel::Result<Product> {
    let admin = login_as_admin().await?;
    let sku = fake(|fake| fake.uuid().to_string());

    let product = store_product(
        app,
        &admin,
        json!({ "type": "downloadable", "attribute_family_id": 1, "sku": sku }),
    )
    .await?;

    let data = merge(
        json!({
            "sku": sku,
            "url_key": fake(|fake| fake.unique().slug()),
            "name": "Test Downloadable Product",
            "short_description": "A short description for the downloadable product.",
            "description": "A full description for the downloadable product.",
            "price": 49.99,
            "channel": default_channel_code().await?,
            "locale": translator::locale(),
            "status": 1,
            "visible_individually": 1,
            "new": 1,
            "featured": 1,
            "downloadable_links": {
                "link_0": {
                    "en": { "title": "Link One" },
                    "price": 10,
                    "downloads": "5",
                    "sort_order": "0",
                    "type": "url",
                    "url": "https://example.com/file1.pdf",
                    "sample_type": "url",
                    "sample_url": "https://example.com/sample1.pdf",
                },
                "link_1": {
                    "en": { "title": "Link Two" },
                    "price": 20,
                    "downloads": "10",
                    "sort_order": "1",
                    "type": "url",
                    "url": "https://example.com/file2.pdf",
                },
            },
            "downloadable_samples": {
                "sample_0": {
                    "title": "Sample One",
                    "sort_order": "0",
                    "type": "url",
                    "url": "https://example.com/sample.pdf",
                },
            },
        }),
        overrides,
    );

    update_product(app, &admin, &product, data).await
}

/// The store request every `storeAndUpdate*` method opens with, and the product it created.
async fn store_product(app: &Application, admin: &Admin, data: Value) -> laravel::Result<Product> {
    let sku = data["sku"].as_str().unwrap_or_default().to_owned();

    app.post(route("admin.catalog.products.store"))
        .with_session(admin_session(admin))
        .json(data)
        .await
        .assert_ok();

    Product::query().filter(Product::sku.eq(sku)).first_or_fail().await
}

/// The update request every `storeAndUpdate*` method closes with, and the product it saved.
async fn update_product(app: &Application, admin: &Admin, product: &Product, data: Value) -> laravel::Result<Product> {
    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(admin))
        .json(data)
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    Product::query().find_or_fail(product.id).await
}

/// `buildAttributeValue($sequence, ...)`: the row at `index` of the product's attribute values,
/// one per code of the default family.
fn build_attribute_value(
    value: AttributeValueCreate,
    fake: &mut Faker,
    index: usize,
    attributes: &HashMap<String, Attribute>,
    locale: &str,
    channel: &str,
    overrides: &Value,
) -> AttributeValueCreate {
    let code = PRODUCT_ATTRIBUTE_CODES[index % PRODUCT_ATTRIBUTE_CODES.len()];

    let Some(attribute) = attributes.get(code) else {
        return value.attribute_id(1u32);
    };

    get_default_attribute_value(value, fake, code, locale, channel, overrides).attribute_id(attribute.id)
}

/// `getDefaultAttributeValue($code, ...)`: the override given for the attribute, or a value fit
/// for it, in the channel and locale where the attribute is scoped.
fn get_default_attribute_value(
    value: AttributeValueCreate,
    fake: &mut Faker,
    code: &str,
    locale: &str,
    channel: &str,
    overrides: &Value,
) -> AttributeValueCreate {
    if let Some(columns) = overrides.get(code).filter(|columns| !columns.is_null()) {
        return fill_columns(value, columns);
    }

    match code {
        "sku" => value.text_value(fake.uuid().to_string()),
        "name" => value.text_value(fake.words(3)).locale(locale),
        "url_key" => value.text_value(fake.unique().slug()).locale(locale),
        "guest_checkout" | "new" | "featured" | "visible_individually" => value.boolean_value(true),
        "manage_stock" | "status" | "allow_rma" => value.boolean_value(true).channel(channel),
        "meta_title" | "meta_keywords" | "meta_description" | "short_description" => {
            value.text_value(fake.sentence()).locale(locale)
        }
        "description" => value.text_value(fake.paragraph()).locale(locale),
        "price" => value.float_value(fake.decimal(1..=1000, 2)),
        "cost" | "special_price" => value.float_value(None::<Decimal>),
        "special_price_from" | "special_price_to" => value.date_value(None::<civil::Date>).channel(channel),
        "weight" | "height" | "width" | "length" => value.text_value(fake.number(1..=100).to_string()),
        "product_number" => value.text_value(numerify(fake, "bagisto-#########")),
        "tax_category_id" | "rma_rule_id" => value.integer_value(None::<i32>).channel(channel),
        "color" | "size" | "brand" => value.integer_value(None::<i32>),
        _ => value,
    }
}

/// An override's columns set on the attribute value: an object of columns, or a scalar that
/// becomes its `text_value`.
fn fill_columns(mut value: AttributeValueCreate, columns: &Value) -> AttributeValueCreate {
    let Value::Object(columns) = columns else {
        return value.text_value(text(columns));
    };

    for (column, given) in columns {
        value = match column.as_str() {
            "text_value" => value.text_value(text(given)),
            "boolean_value" => value.boolean_value(given.as_bool().or_else(|| given.as_i64().map(|flag| flag != 0))),
            "integer_value" => value.integer_value(given.as_i64().map(|number| number as i32)),
            "float_value" => value.float_value(given.as_f64().map(decimal)),
            "date_value" => value.date_value(given.as_str().map(|date| {
                date.parse::<civil::Date>()
                    .expect("the date_value override is a Y-m-d date")
            })),
            "json_value" => value.json_value((!given.is_null()).then(|| given.clone())),
            "locale" => value.locale(text(given)),
            "channel" => value.channel(text(given)),
            "attribute_id" => value.attribute_id(given.as_u64().expect("the attribute id is a number") as u32),
            other => panic!("the attribute value has no [{other}] column"),
        };
    }

    value
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => Some(if *flag { "1".into() } else { String::new() }),
        other => Some(other.to_string()),
    }
}

/// A price as the decimal columns store it.
pub fn decimal(price: f64) -> Decimal {
    Decimal::try_from(price).expect("the price is a finite number")
}

/// `syncSkuAttributeValue($product, $attributes)`: the sku attribute value set to the product's sku.
async fn sync_sku_attribute_value(product: &Product, attributes: &HashMap<String, Attribute>) -> laravel::Result<()> {
    let Some(sku) = attributes.get("sku") else {
        return Ok(());
    };

    update!(ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product.id))
        .filter(ProductAttributeValue::attribute_id.eq(sku.id)) {
        text_value: Some(product.sku.clone()),
    })
    .await?;

    Ok(())
}

/// `syncUniqueIds($product)`: each attribute value's unique id, which carries the channel and
/// locale only where the attribute is scoped.
async fn sync_unique_ids(product: &Product) -> laravel::Result<()> {
    let values = ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product.id))
        .get()
        .await?;
    let attribute_ids: Vec<u32> = values.iter().map(|value| value.attribute_id).collect();
    let attributes: HashMap<u32, Attribute> = Attribute::query()
        .filter(Attribute::id.is_in(attribute_ids))
        .get()
        .await?
        .into_iter()
        .map(|attribute| (attribute.id, attribute))
        .collect();

    for mut value in values {
        let attribute = &attributes[&value.attribute_id];

        let unique_id = [
            value.channel.clone().filter(|_| attribute.value_per_channel),
            value.locale.clone().filter(|_| attribute.value_per_locale),
            Some(product.id.to_string()),
            Some(value.attribute_id.to_string()),
        ]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("|");

        update!(value {
            unique_id: Some(unique_id)
        })
        .await?;
    }

    Ok(())
}

/// `superAttributeOptionIds($code, $count)`: the ids of a configurable attribute's first options,
/// resolved by code rather than seeded.
pub async fn super_attribute_option_ids(code: &str, count: u64) -> laravel::Result<Vec<u32>> {
    let attributes = get_attribute_map().await?;
    let attribute = attributes
        .get(code)
        .ok_or_else(|| laravel::Error::msg(format!("The default family has no [{code}] attribute.")))?;

    AttributeOption::query()
        .filter(AttributeOption::attribute_id.eq(attribute.id))
        .order_by(AttributeOption::sort_order)
        .order_by(AttributeOption::id)
        .limit(count)
        .pluck(AttributeOption::id)
        .await
}

/// `getAttributeMap()`: the default family's attributes keyed by code.
///
/// PHP caches the map for the whole suite; each test here runs against its own database copy, so
/// the map is read again per call.
pub async fn get_attribute_map() -> laravel::Result<Arc<HashMap<String, Attribute>>> {
    let attributes = Attribute::query()
        .filter(Attribute::code.is_in(PRODUCT_ATTRIBUTE_CODES))
        .get()
        .await?;

    Ok(Arc::new(
        attributes
            .into_iter()
            .map(|attribute| (attribute.code.clone(), attribute))
            .collect(),
    ))
}

/// `core()->getDefaultChannel()`.
pub async fn default_channel() -> laravel::Result<Channel> {
    core::load()
        .await?
        .default_channel()
        .cloned()
        .ok_or_else(|| laravel::Error::msg("There is no default channel."))
}

/// `core()->getDefaultChannelCode()`.
pub async fn default_channel_code() -> laravel::Result<String> {
    Ok(default_channel().await?.code)
}

/// `$product->fresh()`.
pub async fn fresh(product: &Product) -> laravel::Result<Product> {
    product
        .fresh()
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("Product [{}] no longer exists.", product.id)))
}
