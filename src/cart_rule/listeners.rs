//! Port of `packages/Webkul/CartRule/src/Listeners/Order.php`.

use laravel::model::{create, update};

use super::CouponUsageLimitExceeded;
use crate::models::cart_rule::{CartRule, CartRuleCoupon, CartRuleCouponUsage, CartRuleCustomer};
use crate::support::translator::trans;

/// What `Webkul\CartRule\Listeners\Order::manageCartRule` reads off a saved order.
#[derive(Clone, Debug, Default)]
pub struct OrderCartRules {
    pub discount_amount: f64,
    /// The comma-separated ids of the cart rules the order applied.
    pub applied_cart_rule_ids: String,
    pub coupon_code: Option<String>,
    pub customer_id: Option<u32>,
}

/// Port of `Webkul\CartRule\Listeners\Order::manageCartRule`: for an order with a discount,
/// counts one use of each applied cart rule and of its coupon, overall and for the customer,
/// under row locks, failing with [`super::CouponUsageLimitExceeded`] when a usage limit is
/// already reached.
pub async fn manage_cart_rule(order: &OrderCartRules) -> laravel::Result<()> {
    if order.discount_amount == 0.0 {
        return Ok(());
    }

    process_cart_rule_usage(order).await?;

    process_coupon_usage(order).await
}

/// Port of `Order::processCartRuleUsage`.
async fn process_cart_rule_usage(order: &OrderCartRules) -> laravel::Result<()> {
    let mut cart_rule_ids: Vec<&str> = Vec::new();

    for id in order.applied_cart_rule_ids.split(',') {
        if !id.is_empty() && id != "0" && !cart_rule_ids.contains(&id) {
            cart_rule_ids.push(id);
        }
    }

    for rule_id in cart_rule_ids {
        let Ok(rule_id) = rule_id.trim().parse::<u32>() else {
            continue;
        };

        let Some(mut rule) = CartRule::query()
            .filter(CartRule::id.eq(rule_id))
            .lock_for_update()
            .first()
            .await?
        else {
            continue;
        };

        update!(rule { times_used += 1 }).await?;

        let Some(customer_id) = order.customer_id else {
            continue;
        };

        let rule_customer = CartRuleCustomer::query()
            .filter(CartRuleCustomer::customer_id.eq(customer_id))
            .filter(CartRuleCustomer::cart_rule_id.eq(rule_id))
            .lock_for_update()
            .first()
            .await?;

        match rule_customer {
            Some(mut rule_customer) => {
                if rule.usage_per_customer != 0
                    && i128::from(rule_customer.times_used) >= i128::from(rule.usage_per_customer)
                {
                    return Err(usage_limit_exceeded());
                }

                update!(rule_customer { times_used += 1 }).await?;
            }
            None => {
                create!(CartRuleCustomer {
                    customer_id: customer_id,
                    cart_rule_id: rule_id,
                    times_used: 1u64,
                })
                .await?;
            }
        }
    }

    Ok(())
}

/// Port of `Order::processCouponUsage`.
async fn process_coupon_usage(order: &OrderCartRules) -> laravel::Result<()> {
    let Some(coupon_code) = order.coupon_code.as_deref().filter(|code| !code.is_empty()) else {
        return Ok(());
    };

    let Some(mut coupon) = CartRuleCoupon::query()
        .filter(CartRuleCoupon::code.eq(coupon_code))
        .lock_for_update()
        .first()
        .await?
    else {
        return Ok(());
    };

    if coupon.usage_limit != 0 && coupon.times_used >= coupon.usage_limit {
        return Err(usage_limit_exceeded());
    }

    let mut coupon_usage = None;

    if let Some(customer_id) = order.customer_id
        && coupon.usage_per_customer != 0
    {
        coupon_usage = CartRuleCouponUsage::query()
            .filter(CartRuleCouponUsage::customer_id.eq(customer_id))
            .filter(CartRuleCouponUsage::cart_rule_coupon_id.eq(coupon.id))
            .lock_for_update()
            .first()
            .await?;

        if coupon_usage
            .as_ref()
            .is_some_and(|usage| i64::from(usage.times_used) >= i64::from(coupon.usage_per_customer))
        {
            return Err(usage_limit_exceeded());
        }
    }

    update!(coupon { times_used += 1 }).await?;

    let Some(customer_id) = order.customer_id else {
        return Ok(());
    };

    let coupon_usage = match coupon_usage {
        Some(coupon_usage) => Some(coupon_usage),
        None => {
            CartRuleCouponUsage::query()
                .filter(CartRuleCouponUsage::customer_id.eq(customer_id))
                .filter(CartRuleCouponUsage::cart_rule_coupon_id.eq(coupon.id))
                .first()
                .await?
        }
    };

    match coupon_usage {
        Some(mut coupon_usage) => {
            update!(coupon_usage { times_used += 1 }).await?;
        }
        None => {
            create!(CartRuleCouponUsage {
                customer_id: customer_id,
                cart_rule_coupon_id: coupon.id,
                times_used: 1,
            })
            .await?;
        }
    }

    Ok(())
}

/// `new CouponUsageLimitExceededException(trans('shop::app.checkout.coupon.usage-limit-exceeded'))`.
fn usage_limit_exceeded() -> laravel::Error {
    CouponUsageLimitExceeded {
        message: trans("shop::app.checkout.coupon.usage-limit-exceeded", &[]),
    }
    .into()
}
