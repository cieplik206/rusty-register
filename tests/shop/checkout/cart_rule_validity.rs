//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/CartRuleValidityTest.php`.

use app::cart_rule::helper::cart_rule_query;
use app::models::cart_rule::CartRule;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::support::shop::create_cart_rule_for_pricing;

/// `applicableCartRuleIds()`: the ids of the cart rules that apply at the current moment.
async fn applicable_cart_rule_ids() -> laravel::Result<Vec<u32>> {
    cart_rule_query().pluck(CartRule::id).await
}

/// `travelTo($time)`'s moment: the wall-clock time in the application's UTC timezone.
fn moment(time: &str) -> laravel::Result<Timestamp> {
    Ok(format!("{}Z", time.replace(' ', "T")).parse()?)
}

// Validity Window

#[laravel::test]
async fn should_leave_out_a_cart_rule_that_ended_earlier_in_the_current_hour(app: Application) -> laravel::Result<()> {
    app.travel_to(moment("2026-01-15 10:45:00")?);

    let cart_rule = create_cart_rule_for_pricing(
        json!({
            "starts_from": "2026-01-15 09:00:00",
            "ends_till": "2026-01-15 10:30:00",
        }),
        &[1, 2, 3],
    )
    .await?;

    assert!(!applicable_cart_rule_ids().await?.contains(&cart_rule.id));
    Ok(())
}

#[laravel::test]
async fn should_leave_out_a_cart_rule_that_starts_later_in_the_current_hour(app: Application) -> laravel::Result<()> {
    app.travel_to(moment("2026-11-15 10:05:00")?);

    let cart_rule = create_cart_rule_for_pricing(
        json!({
            "starts_from": "2026-11-15 10:10:00",
            "ends_till": null,
        }),
        &[1, 2, 3],
    )
    .await?;

    assert!(!applicable_cart_rule_ids().await?.contains(&cart_rule.id));
    Ok(())
}

#[laravel::test]
async fn should_apply_a_cart_rule_within_its_start_and_end_times(app: Application) -> laravel::Result<()> {
    app.travel_to(moment("2026-01-15 10:45:00")?);

    let cart_rule = create_cart_rule_for_pricing(
        json!({
            "starts_from": "2026-01-15 10:40:00",
            "ends_till": "2026-01-15 10:50:00",
        }),
        &[1, 2, 3],
    )
    .await?;

    assert!(applicable_cart_rule_ids().await?.contains(&cart_rule.id));
    Ok(())
}
