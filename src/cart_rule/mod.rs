//! Bagisto's `Webkul\CartRule` package: cart rules, their coupons and their usage.

pub mod cart_rules;
pub mod helper;
pub mod listeners;

/// Port of `Webkul\CartRule\Exceptions\CouponUsageLimitExceededException`: an order would use a
/// coupon past its global, per-customer or cart rule usage limit.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct CouponUsageLimitExceeded {
    pub message: String,
}
