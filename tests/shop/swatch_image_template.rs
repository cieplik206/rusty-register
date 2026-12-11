//! Port of `packages/Webkul/Shop/tests/Feature/SwatchImageTemplateTest.php`.

use std::collections::BTreeMap;

use app::image_cache::{self, Large, Medium, Small, Template};
use app::models::attribute::{Attribute, AttributeOption};
use app::models::core::Channel;
use app::models::product::Product;
use app::product::helpers::configurable_option::{self, AttributeOptionsData};
use app::support::{core, php, storage as remote_storage};
use laravel::db::{self, values};
use laravel::model::{create, update};
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::fixtures::image_cache::{self as fixtures, SquareProductCard};
use crate::fixtures::images::{fake_image, has_key, pairs, url};
use crate::support::merge;
use crate::support::product::{create_simple_product, default_channel};

/// `channelRunningSwatchTemplates($code, $templates, $swatchImages)`: a storefront theme with image
/// templates and a swatch image list, run by a channel on its own host. PHP defaults the list to
/// `[]`.
async fn channel_running_swatch_templates(
    code: &str,
    templates: Value,
    swatch_images: Value,
) -> laravel::Result<Channel> {
    image_cache::configure(
        &format!("themes.shop.{code}"),
        merge(
            image_cache::configured("themes.shop.default"),
            json!({
                "name": php::ucfirst(code),
                "customize": {
                    "image_cache": {
                        "templates": templates,
                        "swatch_images": swatch_images,
                    },
                },
            }),
        ),
    );

    create!(Channel::factory() {
        theme: code,
        hostname: format!("http://{code}.test"),
    })
    .await
}

struct Bench {
    disk: FakeDisk,
    attribute: Attribute,
    path: String,
    option: AttributeOption,
    product: Product,
}

impl Bench {
    /// `[$attribute->id => [$option->id => [$product->id]]]`.
    fn options(&self) -> AttributeOptionsData {
        BTreeMap::from([(
            self.attribute.id,
            BTreeMap::from([(self.option.id, vec![self.product.id])]),
        )])
    }

    /// The first option of the attribute among the attributes data.
    fn first_option(&self, attributes: &[Value]) -> Value {
        attributes
            .iter()
            .find(|attribute| attribute["id"] == json!(self.attribute.id))
            .map(|attribute| attribute["options"][0].clone())
            .unwrap_or(Value::Null)
    }

    /// `$this->option->fresh()`.
    async fn fresh_option(&self) -> laravel::Result<AttributeOption> {
        self.option
            .fresh()
            .await?
            .ok_or_else(|| laravel::Error::msg(format!("Attribute option [{}] no longer exists.", self.option.id)))
    }
}

/// `swatchOptionOn($channel)`: the swatch option the configurable product config hands the
/// storefront on a channel.
async fn swatch_option_on(bench: &Bench, channel: &Channel) -> laravel::Result<Value> {
    core::refresh().await?.set_current_channel(channel.id);

    let attributes = configurable_option::get_attributes_data(&bench.product, &bench.options(), true).await?;

    Ok(bench.first_option(&attributes))
}

/// `beforeEach`.
async fn before_each(app: &Application) -> laravel::Result<Bench> {
    fixtures::register();

    let disk = storage::fake(&app.config().filesystems.default)?;

    image_cache::configure(
        "imagecache.templates",
        json!({
            "small": Small::CLASS,
            "medium": Medium::CLASS,
            "large": Large::CLASS,
        }),
    );

    let attribute = create!(Attribute::factory() {
        r#type: "select",
        swatch_type: "image",
    })
    .await?;

    let path = format!("attribute-options/swatch-{}.png", attribute.id);

    disk.put(&path, fake_image("swatch.png", 300, 300).await?).await?;

    let option = create!(attribute.options() {
        admin_name: "Green",
        sort_order: 1,
        swatch_value: path.clone(),
    })
    .await?;

    let product = create_simple_product(json!({})).await?;

    db::table("product_super_attributes")
        .insert(values! { product_id: product.id, attribute_id: attribute.id })
        .await?;

    Ok(Bench {
        disk,
        attribute,
        path,
        option,
        product,
    })
}

// ============================================================================
// Swatch Value Url
// ============================================================================

#[laravel::test]
async fn should_give_the_swatch_value_url_of_the_model_as_the_url_of_the_stored_file(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    assert_eq!(
        bench.fresh_option().await?.swatch_value_url().await?,
        Some(bench.disk.url(&bench.path).await?)
    );

    Ok(())
}

#[laravel::test]
async fn should_keep_a_theme_template_out_of_the_swatch_value_url_of_the_model(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let channel = channel_running_swatch_templates(
        "fashion",
        json!({ "small": SquareProductCard::CLASS }),
        json!(["small"]),
    )
    .await?;

    core::refresh().await?.set_current_channel(channel.id);

    assert_eq!(
        bench.fresh_option().await?.swatch_value_url().await?,
        Some(bench.disk.url(&bench.path).await?)
    );
    assert!(
        !bench
            .fresh_option()
            .await?
            .swatch_value_url()
            .await?
            .unwrap_or_default()
            .contains("cache/")
    );

    Ok(())
}

// ============================================================================
// Swatch Images
// ============================================================================

#[laravel::test]
async fn should_give_an_image_swatch_the_core_sizes_and_the_original_when_the_theme_lists_nothing(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let option = swatch_option_on(
        &bench,
        &channel_running_swatch_templates("plain", Value::Null, json!([])).await?,
    )
    .await?;

    assert_eq!(
        option["swatch_value"],
        json!(url(&format!("cache/small/{}", bench.path)))
    );
    assert_eq!(
        pairs(&option["swatch_image"]),
        pairs(&json!({
            "small_image_url": url(&format!("cache/small/{}", bench.path)),
            "medium_image_url": url(&format!("cache/medium/{}", bench.path)),
            "large_image_url": url(&format!("cache/large/{}", bench.path)),
            "original_image_url": url(&format!("cache/original/{}", bench.path)),
            "alt": "Green",
        }))
    );

    Ok(())
}

#[laravel::test]
async fn should_give_an_image_swatch_a_url_for_a_template_the_theme_lists_for_swatch_images(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let swatch = channel_running_swatch_templates(
        "fashion",
        json!({ "swatch_card": SquareProductCard::CLASS }),
        json!(["swatch_card"]),
    )
    .await?;

    let plain =
        channel_running_swatch_templates("plain", json!({ "swatch_card": SquareProductCard::CLASS }), json!([]))
            .await?;

    assert_eq!(
        swatch_option_on(&bench, &swatch).await?["swatch_image"]["swatch_card_image_url"],
        json!(url(&format!("cache/swatch_card/{}", bench.path)))
    );
    assert!(!has_key(
        &swatch_option_on(&bench, &plain).await?["swatch_image"],
        "swatch_card_image_url"
    ));

    Ok(())
}

#[laravel::test]
async fn should_give_an_image_swatch_as_its_stored_file_when_the_attributes_are_asked_for_without_image_urls(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let channel = channel_running_swatch_templates(
        "fashion",
        json!({ "swatch_card": SquareProductCard::CLASS }),
        json!(["swatch_card"]),
    )
    .await?;

    core::refresh().await?.set_current_channel(channel.id);

    let attributes = configurable_option::get_attributes_data(&bench.product, &bench.options(), false).await?;

    let option = bench.first_option(&attributes);

    assert_eq!(option["swatch_value"], json!(bench.disk.url(&bench.path).await?));
    assert!(!has_key(&option, "swatch_image"));

    Ok(())
}

#[laravel::test]
async fn should_give_a_color_swatch_no_swatch_image(app: Application) -> laravel::Result<()> {
    let mut bench = before_each(&app).await?;

    update!(bench.attribute { swatch_type: "color" }).await?;

    update!(bench.option { swatch_value: "#33aa66" }).await?;

    let option = swatch_option_on(&bench, &default_channel().await?).await?;

    assert_eq!(option["swatch_image"], Value::Null);
    assert_eq!(option["swatch_value"], json!("#33aa66"));

    Ok(())
}

#[laravel::test]
async fn should_size_an_image_swatch_through_the_image_cache_on_a_disk_that_is_not_local(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    remote_storage::fake_remote_default_disk(|path| format!("https://cdn.example.com/{path}"));

    let option = swatch_option_on(&bench, &default_channel().await?).await?;

    assert_eq!(
        option["swatch_value"],
        json!(url(&format!("cache/small/{}", bench.path)))
    );
    assert_eq!(
        option["swatch_image"]["large_image_url"],
        json!(url(&format!("cache/large/{}", bench.path)))
    );

    Ok(())
}
