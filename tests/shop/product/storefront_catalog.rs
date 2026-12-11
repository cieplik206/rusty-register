use std::fs;

use app::models::attribute::{Attribute, AttributeOption};
use app::models::product::Product;
use app::product::card_family::{
    self, ListedUnavailableVariant, ProductCardFamily, ProductCardFamilyMember, ProductSizeChart,
};
use app::support::core::{self, config};
use app::support::{translator, views};
use laravel::db::{self, col, values};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::{create_simple_product, store_and_update_configurable_product};
use crate::support::{route, route_with};

#[laravel::test]
async fn storefront_catalog_theme_resolves_pages_partials_and_fallback(app: Application) -> laravel::Result<()> {
    let themes = laravel::config().app.resource_path("views/shop/themes");
    fs::create_dir_all(&themes)?;
    let dir = tempfile::Builder::new().prefix("sample-").tempdir_in(&themes)?;
    let code = dir.path().file_name().unwrap().to_str().unwrap();
    fs::create_dir(dir.path().join("customers"))?;
    fs::write(
        dir.path().join("customers/sign-in.html"),
        "{% include 'shop.customers.greeting' %} {{ store_composer }}",
    )?;
    fs::write(dir.path().join("customers/greeting.html"), "Custom greeting")?;
    fs::create_dir(dir.path().join("products"))?;
    fs::write(
        dir.path().join("products/simple.html"),
        "Simple card {{ product.sku }} {{ product_composer }}",
    )?;
    let mut theme = config::get("themes.shop.default").unwrap().clone();
    theme["name"] = json!("Sample");
    config::set(&format!("themes.shop.{code}"), theme);
    let mut channel = core::load().await?.current_channel().unwrap().clone();
    update!(channel {
        theme: Some(code.to_owned())
    })
    .await?;
    core::current().set_current_channel_to(channel);
    views::composer(&["shop::customers.sign-in"], || {
        laravel::view::share("store_composer", "Composed")
    });
    let response = app.get(route("shop.customer.session.index")).await;
    response.assert_ok().assert_see("Custom greeting Composed");
    views::composer(&["shop::products.view"], || {
        laravel::view::share("product_composer", "Original composer")
    });
    let product = create_simple_product(json!({})).await?;
    let key = product.attribute_value("url_key").await?;
    app.get(route_with(
        "shop.product_or_category.index",
        vec![key.as_str().unwrap().into()],
    ))
    .await
    .assert_ok()
    .assert_see(&format!("Simple card {} Original composer", product.sku));
    assert_eq!(
        views::resolve_shop_view("shop::checkout.cart.index"),
        "shop.checkout.cart.index"
    );
    assert_eq!(views::resolve_shop_view("admin::users.edit"), "admin.users.edit");
    Ok(())
}

#[laravel::test]
async fn storefront_catalog_family_obeys_channel_locale_visibility_and_order(_app: Application) -> laravel::Result<()> {
    let core = core::load().await?;
    let channel = core.current_channel().unwrap();
    let first = create_simple_product(json!({})).await?;
    let second = create_simple_product(json!({})).await?;
    let hidden = create_simple_product(json!({"visible_individually":{"boolean_value":false}})).await?;
    let detached = create_simple_product(json!({})).await?;
    detached.channels().sync(Vec::<u32>::new()).await?;
    let family = create!(ProductCardFamily {
        labels: json!({"en":" Colour "})
    })
    .await?;
    for (product, position, label) in [
        (&first, 1u32, "Blue"),
        (&second, 0, "Red"),
        (&hidden, 2, "Hidden"),
        (&detached, 3, "Detached"),
    ] {
        create!(ProductCardFamilyMember {
            family_id: family.id,
            product_id: product.id,
            position: position,
            labels: json!({"en":label}),
        })
        .await?;
    }
    let family = card_family::for_storefront(&first, channel).await?.unwrap();
    assert_eq!(family["axis"], "Colour");
    assert_eq!(family["cards"].as_array().unwrap().len(), 2);
    assert_eq!(family["cards"][0]["id"], second.id);
    assert_eq!(family["cards"][0]["label"], "Red");
    assert_eq!(family["cards"][1]["current"], true);
    translator::set_locale("unknown");
    assert!(card_family::for_storefront(&first, channel).await?.is_none());
    Ok(())
}

fn app_with_product_badge() -> Application {
    app::testing::configure()
        .with_config(|config, _| {
            views::product_view::register_product_view_enricher(config, |id| async move {
                Ok(serde_json::Map::from_iter([(String::from("addonBadge"), json!(id))]))
            });
        })
        .create()
}

#[laravel::test(app = app_with_product_badge)]
async fn storefront_catalog_simple_stock_and_chart(_app: Application) -> laravel::Result<()> {
    let size = Attribute::query()
        .filter(Attribute::code.eq("size"))
        .first_or_fail()
        .await?;
    let option = create!(AttributeOption {
        attribute_id: size.id,
        admin_name: Some(String::from("XS"))
    })
    .await?;
    let simple = create_simple_product(json!({
        "size":{"integer_value":option.id},
        "short_description":{"text_value":"<b>Soft</b>   fabric","locale":"en"}
    }))
    .await?;
    let card = app::shop::resources::product_card_resource(&simple, None).await?;
    assert_eq!(card["short_description"], "Soft fabric");
    db::table("product_inventory_indices")
        .filter(col("product_id").eq(simple.id))
        .update(values! { qty: 0 })
        .await?;
    let table = json!({"headers":["Size","Length"], "rows":[["M","78 cm"]]});
    create!(ProductSizeChart {
        product_id: simple.id,
        tables: json!({"en":table, "pl":{"headers":[],"rows":[]}})
    })
    .await?;
    assert_eq!(
        card_family::size_chart(simple.id, "pl", "en").await?,
        Some(table.clone())
    );
    let data = views::product_view::product_view_data(&simple).await?;
    assert_eq!(data["sizeChart"], table);
    assert_eq!(data["singleSize"], "XS");
    assert_eq!(data["addonBadge"], simple.id);
    assert_eq!(data["stockAlertProductId"], simple.id);
    assert_eq!(data["stockQuantity"], 0);
    assert!(data["cardFamily"].is_null());
    Ok(())
}

#[laravel::test]
async fn storefront_catalog_lists_only_public_variants_including_unavailable_sizes(
    app: Application,
) -> laravel::Result<()> {
    let parent = store_and_update_configurable_product(&app).await?;
    let variants = Product::query()
        .filter(Product::parent_id.eq(parent.id))
        .order_by(Product::id)
        .get()
        .await?;
    let [sold_out, disabled, listed, available] = variants.as_slice() else {
        panic!("expected four size/colour combinations")
    };
    let status = Attribute::query()
        .filter(Attribute::code.eq("status"))
        .first_or_fail()
        .await?;
    db::table("product_attribute_values")
        .filter(col("attribute_id").eq(status.id))
        .filter(col("product_id").is_in(vec![disabled.id, listed.id]))
        .update(values! {boolean_value:false})
        .await?;
    db::table("product_inventory_indices")
        .filter(col("product_id").eq(sold_out.id))
        .update(values! {qty:0})
        .await?;
    create!(ListedUnavailableVariant { product_id: listed.id }).await?;
    let page = views::product_view::product_view_data(&parent).await?;
    let display = &page["product"]["display_configuration"];
    let purchase = &page["product"]["configuration_config"];
    for variant in [sold_out, listed] {
        let id = variant.id.to_string();
        assert_eq!(display["variants"][&id]["available"], false);
        assert!(
            display["index"][&id]
                .as_object()
                .is_some_and(|options| options.len() == 2)
        );
        assert!(display["variants"][&id]["prices"].is_object());
        assert!(purchase["index"].get(&id).is_none());
    }
    assert_eq!(display["variants"][sold_out.id.to_string()]["quantity"], 0);
    assert_eq!(display["variants"][available.id.to_string()]["available"], true);
    assert!(display["variants"].get(disabled.id.to_string()).is_none());
    assert!(
        display["attributes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|attr| attr["options"].as_array().unwrap().len() == 2)
    );
    Ok(())
}

#[laravel::test]
async fn storefront_catalog_imported_product_images_use_prepared_media_and_family_previews(
    app: Application,
) -> laravel::Result<()> {
    use std::collections::BTreeSet;

    use crate::fixtures::images::fake_image;
    use app::image_cache::controller::{prepare, prepare_template};
    use app::models::product::ProductImage;
    use app::product::helpers::product_image::get_placeholder_url;
    use app::product::media_variants::{generate, sets, stored};
    use futures_util::TryStreamExt;
    use laravel::storage;

    let disk = storage::fake(&app.config().filesystems.default)?;
    let first = create_simple_product(json!({})).await?;
    let second = create_simple_product(json!({})).await?;
    let source = "imports/media/catalog-photo.png";
    let banner = "imports/media/banner.png";
    let legacy = "products/legacy/missing-record.png";
    let bytes = fake_image("photo.png", 440, 540).await?;
    for path in [source, banner, legacy] {
        disk.put(path, bytes.clone()).await?;
    }
    let photo = create!(ProductImage {
        product_id: first.id,
        path: source,
        position: 0u32
    })
    .await?;
    let family = create!(ProductCardFamily {
        labels: json!({"en":"Style"})
    })
    .await?;
    for product in [&first, &second] {
        create!(ProductCardFamilyMember {
            family_id: family.id,
            product_id: product.id,
            labels: json!({"en":"Classic"}),
            image_path: Some(banner.to_owned()),
        })
        .await?;
    }

    let initial: BTreeSet<String> = disk.all_files("").try_collect().await?;
    let placeholder = get_placeholder_url("medium").await?;
    for path in [source, legacy] {
        prepare(path).await?;
        prepare_template(path, "medium", None).await?;
        app.get(format!("/cache/medium/{path}"))
            .await
            .assert_redirect_to(&placeholder);
    }
    app.get(format!("/cache/medium/{banner}")).await.assert_not_found();
    assert_eq!(disk.all_files("").try_collect::<BTreeSet<String>>().await?, initial);

    prepare(banner).await?;
    let prepared: BTreeSet<String> = disk.all_files("").try_collect().await?;
    assert!(prepared.iter().any(|file| file.starts_with("catalog-cache/")));
    app.get(format!("/cache/medium/{banner}"))
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    assert_eq!(disk.all_files("").try_collect::<BTreeSet<String>>().await?, prepared);

    generate(photo.id).await?;
    let generated: BTreeSet<String> = disk.all_files("").try_collect().await?;
    let media = stored(photo.id, source).await?.expect("prepared product media");
    let variants = sets(&media, "default").await?;
    let medium = variants["tile"]["src"].as_str().expect("medium product conversion");
    app.get(format!("/cache/medium/{source}"))
        .await
        .assert_redirect_to(medium);
    let channel = core::load().await?.current_channel().unwrap().clone();
    let cards = card_family::for_storefront(&first, &channel).await?.unwrap();
    let current = cards["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["current"] == true)
        .unwrap();
    assert_eq!(current["preview"], variants["gallery"]["src"]);
    assert_ne!(current["preview"], medium);
    assert!(current["image"].as_str().unwrap().ends_with(banner));
    assert_ne!(current["preview"], current["image"]);
    assert_eq!(disk.all_files("").try_collect::<BTreeSet<String>>().await?, generated);
    Ok(())
}
