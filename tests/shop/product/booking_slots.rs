//! Requesting rental slots before a date is picked.

use app::models::booking_product::{BookingProduct, BookingProductRentalSlot};
use app::models::product::Product;
use app::support::php;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::create_simple_product;
use crate::support::route_with;

#[laravel::test]
async fn should_read_an_empty_date_as_today_as_carbon_does(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;
    laravel::model::update!(Product::query().filter(Product::id.eq(product.id)) { r#type: "booking" }).await?;

    let booking_product = create!(BookingProduct {
        r#type: "rental",
        qty: 10,
        available_every_week: true,
        product_id: product.id,
    })
    .await?;

    create!(BookingProductRentalSlot {
        booking_product_id: booking_product.id,
        renting_type: "daily_hourly",
        same_slot_all_days: true,
        slots: json!([{ "from": "10:00", "to": "11:00" }]),
    })
    .await?;

    let url = route_with("shop.booking_product.slots.index", vec![booking_product.id.into()]);

    let empty = app.get(format!("{url}?date=")).await;
    empty.assert_ok();

    let today = app.get(format!("{url}?date={}", php::now().date())).await;
    assert_eq!(empty.json(), today.json());
    Ok(())
}
