//! A test application on Bagisto's schema, and the sales rows return requests hang off.

use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use rusty_register_rma::enums::DefaultRmaStatus;
use rusty_register_rma::models::{RMA, RMAItem};

/// Reads the application's `.env.testing`; `TEST_DATABASE_URL` switches the database, as it does
/// for the application's own tests.
pub fn create() -> Application {
    let database = std::env::var("TEST_DATABASE_URL").ok();

    Application::configure()
        .for_testing(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .with_envs(database.iter().map(|url| ("DATABASE_URL", url.as_str())))
        .with_migrations(rusty_register_schema::migrations())
        .refresh_database()
        .create()
}

/// An order in the given status, placed at the application clock.
pub async fn order(status: &str) -> laravel::Result<u32> {
    let now = laravel::now().timestamp();

    let id = db::table("orders")
        .insert_get_id(
            values! {
                increment_id: laravel::str::random(16),
                status: status,
                created_at: now,
                updated_at: now,
            },
            "id",
        )
        .await?;

    Ok(id as u32)
}

/// An item of the order, ordered at the application clock and returnable for `return_period` days.
pub async fn order_item(order_id: u32, qty_ordered: i32, return_period: Option<i32>) -> laravel::Result<u32> {
    let now = laravel::now().timestamp();

    let id = db::table("order_items")
        .insert_get_id(
            values! {
                order_id: order_id,
                qty_ordered: qty_ordered,
                rma_return_period: return_period,
                created_at: now,
                updated_at: now,
            },
            "id",
        )
        .await?;

    Ok(id as u32)
}

/// A return request of the order in the given status. The schema alone seeds no statuses, so the
/// status's row is created with it.
pub async fn rma(order_id: u32, status: DefaultRmaStatus) -> laravel::Result<RMA> {
    let seeded = db::table("rma_statuses")
        .filter(col("id").eq(status.value()))
        .count()
        .await?;

    if seeded == 0 {
        db::table("rma_statuses")
            .insert(values! { id: status.value(), title: format!("{status:?}") })
            .await?;
    }

    create!(RMA {
        order_id,
        rma_status_id: Some(status.value()),
    })
    .await
}

/// The request's item: `quantity` of the ordered item.
pub async fn rma_item(rma: &RMA, order_item_id: u32, quantity: u32) -> laravel::Result<RMAItem> {
    create!(RMAItem {
        rma_id: Some(rma.id),
        order_item_id: Some(order_item_id),
        quantity,
    })
    .await
}
