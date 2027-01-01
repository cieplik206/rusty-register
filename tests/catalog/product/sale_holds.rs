//! Products kept from sale while another system goes on reporting their stock.

use app::inventory::{
    holds,
    levels::{Level, Report, report},
};
use app::models::product::ProductInventoryIndex;
use laravel::{db, testing::prelude::*};
use serde_json::json;

use crate::support::product::{create_simple_product, default_channel};

async fn saleable(id: u32) -> laravel::Result<i32> {
    let channel = default_channel().await?.id;
    Ok(ProductInventoryIndex::query()
        .filter(ProductInventoryIndex::product_id.eq(id) & ProductInventoryIndex::channel_id.eq(channel))
        .first_or_fail()
        .await?
        .qty)
}

#[laravel::test]
async fn a_held_product_is_not_for_sale_until_every_source_releases_it(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;
    let (one, two) = (["missing_sku".to_owned()], ["bundle".to_owned()]);
    assert!(holds::set(product.id, "import", &one).await?);
    assert!(!holds::set(product.id, "import", &one).await?);
    holds::set(product.id, "other", &two).await?;
    assert_eq!(saleable(product.id).await?, 0);

    let source = db::query!("SELECT id FROM inventory_sources WHERE code='default'")
        .scalar::<u32>()
        .await?
        .unwrap();
    let from = Report {
        system: "pms",
        reference: "test",
        inventory_source: source,
        channel: None,
        sent_at: laravel::now().timestamp(),
    };
    report(
        &from,
        &[Level {
            sku: product.sku.clone(),
            qty: 7,
            version: Some(1),
            item_revision: None,
            availability_revision: None,
        }],
    )
    .await?;
    assert_eq!(saleable(product.id).await?, 0, "the stock system does not release it");

    holds::set(product.id, "import", &[]).await?;
    assert_eq!(saleable(product.id).await?, 0);
    holds::set(product.id, "other", &[]).await?;
    assert_eq!(saleable(product.id).await?, 7);
    Ok(())
}

#[laravel::test]
async fn a_hold_also_stops_unmanaged_stock(_app: Application) -> laravel::Result<()> {
    use app::product::type_instance::type_instance;
    let product = create_simple_product(json!({"manage_stock": false})).await?;
    assert!(type_instance(&product).have_sufficient_quantity(1).await?);
    holds::set(product.id, "import", &["missing_sku".to_owned()]).await?;
    assert!(!type_instance(&product).have_sufficient_quantity(1).await?);
    assert!(!type_instance(&product).is_saleable().await?);
    holds::set(product.id, "import", &[]).await?;
    assert!(type_instance(&product).have_sufficient_quantity(1).await?);
    Ok(())
}
