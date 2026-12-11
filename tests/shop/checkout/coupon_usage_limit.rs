//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/CouponUsageLimitTest.php`.

use app::cart_rule::CouponUsageLimitExceeded;
use app::cart_rule::listeners::{OrderCartRules, manage_cart_rule};
use app::models::cart_rule::{CartRule, CartRuleCoupon, CartRuleCouponUsage, CartRuleCustomer};
use app::models::customer::Customer;
use app::support::core;
use app::support::translator::trans;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::{json_values, merge};

/// `createCartRuleWithCoupon($ruleOverrides, $couponOverrides)`: a cart rule and its coupon,
/// wired to the current channel and every customer group.
async fn create_cart_rule_with_coupon(
    rule_overrides: Value,
    coupon_overrides: Value,
) -> laravel::Result<(CartRule, CartRuleCoupon)> {
    let mut cart_rule = CartRule::factory().create().await?;
    cart_rule
        .update_values(json_values(&merge(
            json!({
                "name": "Race Condition Test Rule",
                "coupon_type": 1,
                "action_type": "by_percent",
                "discount_amount": 50,
                "status": 1,
                "usage_per_customer": 0,
                "uses_per_coupon": 0,
                "times_used": 0,
            }),
            rule_overrides,
        )))
        .await?;

    let channel_id = core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;

    db::table("cart_rule_channels")
        .insert(values! { cart_rule_id: cart_rule.id, channel_id: channel_id })
        .await?;

    for customer_group_id in [1u32, 2, 3] {
        db::table("cart_rule_customer_groups")
            .insert(values! { cart_rule_id: cart_rule.id, customer_group_id: customer_group_id })
            .await?;
    }

    let mut coupon = create!(CartRuleCoupon::factory() { cart_rule_id: cart_rule.id }).await?;
    coupon
        .update_values(json_values(&merge(
            json!({
                "cart_rule_id": cart_rule.id,
                "code": "TESTCOUPON",
                "usage_limit": 1,
                "usage_per_customer": 1,
                "times_used": 0,
                "is_primary": 1,
            }),
            coupon_overrides,
        )))
        .await?;

    Ok((cart_rule, coupon))
}

/// `fakeOrder($cartRuleId, $couponCode, $customerId)`: a stand-in order carrying the only fields
/// the listener reads off a saved order.
fn fake_order(cart_rule_id: u32, coupon_code: Option<&str>, customer_id: Option<u32>) -> OrderCartRules {
    OrderCartRules {
        discount_amount: 50.0,
        applied_cart_rule_ids: cart_rule_id.to_string(),
        coupon_code: coupon_code.map(str::to_owned),
        customer_id,
    }
}

/// `couponUsageLimitMessage()`: the translated message a usage limit failure carries, guarded
/// against an unresolved key.
fn coupon_usage_limit_message() -> String {
    let message = trans("shop::app.checkout.coupon.usage-limit-exceeded", &[]);

    assert!(!message.contains("::"));

    message
}

/// `expect(fn () => ...)->toThrow(CouponUsageLimitExceededException::class, $message)`.
fn assert_usage_limit_exceeded(result: laravel::Result<()>) {
    let error = result.expect_err("the listener should refuse the coupon");

    let exceeded = error
        .downcast_ref::<CouponUsageLimitExceeded>()
        .unwrap_or_else(|| panic!("expected a CouponUsageLimitExceeded, got: {error}"));

    assert_eq!(exceeded.message, coupon_usage_limit_message());
}

// Usage Limits

#[laravel::test]
async fn should_increment_coupon_and_rule_usage_correctly_on_successful_order(app: Application) -> laravel::Result<()> {
    let (mut cart_rule, mut coupon) = create_cart_rule_with_coupon(
        json!({ "usage_per_customer": 5 }),
        json!({ "usage_limit": 10, "usage_per_customer": 5, "times_used": 2 }),
    )
    .await?;

    let customer = Customer::factory().create().await?;

    let order = fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer.id));

    manage_cart_rule(&order).await?;

    coupon.refresh().await?;

    cart_rule.refresh().await?;

    assert_eq!(coupon.times_used, 3);
    assert_eq!(cart_rule.times_used, 1);

    app.assert_database_has(
        "cart_rule_coupon_usage",
        json!({ "customer_id": customer.id, "cart_rule_coupon_id": coupon.id, "times_used": 1 }),
    )
    .await;

    app.assert_database_has(
        "cart_rule_customers",
        json!({ "customer_id": customer.id, "cart_rule_id": cart_rule.id, "times_used": 1 }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_throw_when_coupon_global_usage_limit_is_already_exhausted(_app: Application) -> laravel::Result<()> {
    let (cart_rule, mut coupon) = create_cart_rule_with_coupon(
        json!({}),
        json!({ "usage_limit": 1, "usage_per_customer": 0, "times_used": 1 }),
    )
    .await?;

    let customer = Customer::factory().create().await?;

    let order = fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer.id));

    assert_usage_limit_exceeded(manage_cart_rule(&order).await);

    coupon.refresh().await?;

    assert_eq!(coupon.times_used, 1);
    Ok(())
}

#[laravel::test]
async fn should_throw_when_per_customer_coupon_usage_limit_is_already_exhausted(
    _app: Application,
) -> laravel::Result<()> {
    let (cart_rule, mut coupon) = create_cart_rule_with_coupon(
        json!({}),
        json!({ "usage_limit": 100, "usage_per_customer": 1, "times_used": 0 }),
    )
    .await?;

    let customer = Customer::factory().create().await?;

    create!(CartRuleCouponUsage {
        customer_id: customer.id,
        cart_rule_coupon_id: coupon.id,
        times_used: 1,
    })
    .await?;

    let order = fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer.id));

    assert_usage_limit_exceeded(manage_cart_rule(&order).await);

    coupon.refresh().await?;

    assert_eq!(coupon.times_used, 0);
    Ok(())
}

#[laravel::test]
async fn should_throw_when_per_customer_cart_rule_usage_limit_is_already_exhausted(
    _app: Application,
) -> laravel::Result<()> {
    let (cart_rule, coupon) = create_cart_rule_with_coupon(
        json!({ "usage_per_customer": 1 }),
        json!({ "usage_limit": 100, "usage_per_customer": 100, "times_used": 0 }),
    )
    .await?;

    let customer = Customer::factory().create().await?;

    create!(CartRuleCustomer {
        customer_id: customer.id,
        cart_rule_id: cart_rule.id,
        times_used: 1u64,
    })
    .await?;

    let order = fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer.id));

    assert_usage_limit_exceeded(manage_cart_rule(&order).await);
    Ok(())
}

#[laravel::test]
async fn should_not_throw_when_coupon_has_no_usage_limits(_app: Application) -> laravel::Result<()> {
    let (cart_rule, mut coupon) = create_cart_rule_with_coupon(
        json!({ "usage_per_customer": 0 }),
        json!({ "usage_limit": 0, "usage_per_customer": 0, "times_used": 999 }),
    )
    .await?;

    let customer = Customer::factory().create().await?;

    let order = fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer.id));

    manage_cart_rule(&order).await?;

    coupon.refresh().await?;

    assert_eq!(coupon.times_used, 1000);
    Ok(())
}

#[laravel::test]
async fn should_allow_different_customers_to_use_coupon_when_global_limit_is_not_reached(
    app: Application,
) -> laravel::Result<()> {
    let (cart_rule, mut coupon) = create_cart_rule_with_coupon(
        json!({}),
        json!({ "usage_limit": 3, "usage_per_customer": 1, "times_used": 0 }),
    )
    .await?;

    let customer1 = Customer::factory().create().await?;

    let customer2 = Customer::factory().create().await?;

    manage_cart_rule(&fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer1.id))).await?;

    coupon.refresh().await?;

    assert_eq!(coupon.times_used, 1);

    manage_cart_rule(&fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer2.id))).await?;

    coupon.refresh().await?;

    assert_eq!(coupon.times_used, 2);

    app.assert_database_has(
        "cart_rule_coupon_usage",
        json!({ "customer_id": customer1.id, "cart_rule_coupon_id": coupon.id, "times_used": 1 }),
    )
    .await;

    app.assert_database_has(
        "cart_rule_coupon_usage",
        json!({ "customer_id": customer2.id, "cart_rule_coupon_id": coupon.id, "times_used": 1 }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_second_use_of_the_same_coupon_by_the_same_customer(_app: Application) -> laravel::Result<()> {
    let (cart_rule, mut coupon) = create_cart_rule_with_coupon(
        json!({}),
        json!({ "usage_limit": 10, "usage_per_customer": 1, "times_used": 0 }),
    )
    .await?;

    let customer = Customer::factory().create().await?;

    manage_cart_rule(&fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer.id))).await?;

    coupon.refresh().await?;

    assert_eq!(coupon.times_used, 1);

    assert_usage_limit_exceeded(
        manage_cart_rule(&fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer.id))).await,
    );

    coupon.refresh().await?;

    assert_eq!(coupon.times_used, 1);
    Ok(())
}

#[laravel::test]
async fn should_skip_coupon_processing_when_order_has_no_discount_amount(_app: Application) -> laravel::Result<()> {
    let (cart_rule, mut coupon) =
        create_cart_rule_with_coupon(json!({}), json!({ "usage_limit": 1, "times_used": 0 })).await?;

    let order = OrderCartRules {
        discount_amount: 0.0,
        applied_cart_rule_ids: cart_rule.id.to_string(),
        coupon_code: coupon.code.clone(),
        customer_id: Some(1),
    };

    manage_cart_rule(&order).await?;

    coupon.refresh().await?;

    assert_eq!(coupon.times_used, 0);
    Ok(())
}

// Transactions

#[laravel::test]
async fn should_acquire_row_level_locks_during_coupon_usage_validation(_app: Application) -> laravel::Result<()> {
    let (cart_rule, mut coupon) = create_cart_rule_with_coupon(
        json!({}),
        json!({ "usage_limit": 2, "usage_per_customer": 0, "times_used": 0 }),
    )
    .await?;

    let customer = Customer::factory().create().await?;

    db::transaction(async |_| {
        manage_cart_rule(&fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer.id))).await?;

        coupon.refresh().await?;

        assert_eq!(coupon.times_used, 1);

        Ok(())
    })
    .await?;

    coupon.refresh().await?;

    assert_eq!(coupon.times_used, 1);
    Ok(())
}

#[laravel::test]
async fn should_roll_back_coupon_usage_when_transaction_fails(_app: Application) -> laravel::Result<()> {
    let (cart_rule, mut coupon) = create_cart_rule_with_coupon(
        json!({}),
        json!({ "usage_limit": 5, "usage_per_customer": 0, "times_used": 0 }),
    )
    .await?;

    let customer = Customer::factory().create().await?;

    let rolled_back: laravel::Result<()> = db::transaction(async |_| {
        manage_cart_rule(&fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer.id))).await?;

        coupon.refresh().await?;

        assert_eq!(coupon.times_used, 1);

        Err(laravel::Error::msg("DB::rollBack()"))
    })
    .await;
    assert_eq!(
        rolled_back.expect_err("the transaction should roll back").to_string(),
        "DB::rollBack()"
    );

    coupon.refresh().await?;

    assert_eq!(coupon.times_used, 0);
    Ok(())
}

// Usage Records

#[laravel::test]
async fn should_increment_coupon_usage_for_guest_orders_without_per_customer_tracking(
    app: Application,
) -> laravel::Result<()> {
    let (mut cart_rule, mut coupon) = create_cart_rule_with_coupon(
        json!({}),
        json!({ "usage_limit": 10, "usage_per_customer": 1, "times_used": 0 }),
    )
    .await?;

    let order = fake_order(cart_rule.id, coupon.code.as_deref(), None);

    manage_cart_rule(&order).await?;

    coupon.refresh().await?;

    cart_rule.refresh().await?;

    assert_eq!(coupon.times_used, 1);
    assert_eq!(cart_rule.times_used, 1);

    app.assert_database_missing("cart_rule_coupon_usage", json!({ "cart_rule_coupon_id": coupon.id }))
        .await;

    app.assert_database_missing("cart_rule_customers", json!({ "cart_rule_id": cart_rule.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_increment_existing_per_customer_coupon_usage_instead_of_creating_duplicate(
    app: Application,
) -> laravel::Result<()> {
    let (cart_rule, coupon) = create_cart_rule_with_coupon(
        json!({}),
        json!({ "usage_limit": 10, "usage_per_customer": 5, "times_used": 0 }),
    )
    .await?;

    let customer = Customer::factory().create().await?;

    create!(CartRuleCouponUsage {
        customer_id: customer.id,
        cart_rule_coupon_id: coupon.id,
        times_used: 2,
    })
    .await?;

    manage_cart_rule(&fake_order(cart_rule.id, coupon.code.as_deref(), Some(customer.id))).await?;

    app.assert_database_has(
        "cart_rule_coupon_usage",
        json!({ "customer_id": customer.id, "cart_rule_coupon_id": coupon.id, "times_used": 3 }),
    )
    .await;

    assert_eq!(
        CartRuleCouponUsage::query()
            .filter(CartRuleCouponUsage::customer_id.eq(customer.id))
            .filter(CartRuleCouponUsage::cart_rule_coupon_id.eq(coupon.id))
            .count()
            .await?,
        1
    );
    Ok(())
}
