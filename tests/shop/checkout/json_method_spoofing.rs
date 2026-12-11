//! Not a port: the storefront scripts delete cart items with `axios.post(url, { _method: 'DELETE' })`,
//! which Laravel routes by the JSON body's `_method`.

use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::json;

use super::id_at;
use crate::support::product::create_simple_product;
use crate::support::route;
use crate::support::shop::Shopper;

#[laravel::test]
async fn should_route_a_json_post_by_its_method_field(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cart_item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );

    shopper
        .post_json(
            route("shop.api.checkout.cart.destroy"),
            json!({ "_method": "DELETE", "cart_item_id": cart_item_id }),
        )
        .await
        .assert_ok()
        .assert_json_path("message", trans("shop::app.checkout.cart.success-remove", &[]));

    app.assert_database_missing("cart_items", json!({ "id": cart_item_id }))
        .await;
    Ok(())
}
