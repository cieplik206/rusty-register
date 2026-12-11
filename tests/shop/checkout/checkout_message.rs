//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/CheckoutMessageTest.php`.

use app::magic_ai::Agent;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::order::{OrderItemEntry, create_order};
use crate::support::{route, set_config};

// Generated Message

#[laravel::test]
async fn should_escape_the_markup_a_generated_checkout_message_carries(app: Application) -> laravel::Result<()> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    set_config(&[
        ("magic_ai.general.settings.enabled", json!(1)),
        ("magic_ai.storefront_features.checkout_message.enabled", json!(1)),
    ])
    .await?;

    app.swap(Agent::fake(|_| {
        "Thank you <script>alert(1)</script> for your order.".to_owned()
    }));

    let response = app
        .get(route("shop.checkout.onepage.success"))
        .with_session(json!({ "order_id": order.id }))
        .await;
    response.assert_ok();

    response
        .assert_see_html("&lt;script&gt;alert(1)&lt;/script&gt;")
        .assert_dont_see_html("<script>alert(1)</script>");
    Ok(())
}

#[laravel::test]
async fn should_leave_the_checkout_message_out_while_the_feature_is_switched_off(
    app: Application,
) -> laravel::Result<()> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    set_config(&[
        ("magic_ai.general.settings.enabled", json!(1)),
        ("magic_ai.storefront_features.checkout_message.enabled", json!(0)),
    ])
    .await?;

    app.swap(Agent::fake(|_| "Generated message.".to_owned()));

    app.get(route("shop.checkout.onepage.success"))
        .with_session(json!({ "order_id": order.id }))
        .await
        .assert_ok()
        .assert_dont_see("Generated message.");
    Ok(())
}
