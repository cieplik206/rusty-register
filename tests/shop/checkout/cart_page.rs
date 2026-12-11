//! Not a port: the cart page renders, its view reading `Cart::getErrors()`.

use laravel::testing::prelude::*;

use crate::support::route;

#[laravel::test]
async fn should_render_the_cart_page(app: Application) -> laravel::Result<()> {
    app.get(route("shop.checkout.cart.index")).await.assert_ok();
    Ok(())
}
