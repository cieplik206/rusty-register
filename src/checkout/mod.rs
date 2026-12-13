//! Bagisto's `Webkul\Checkout` package: carts and placing orders from them.

pub mod cart;
pub mod cart_address;
pub mod cart_checkout;
pub mod cart_tax;
pub mod events;
pub mod quote;

use laravel::numeric::Decimal;

/// An amount as the decimal columns store it.
pub(crate) fn decimal(value: f64) -> Decimal {
    Decimal::try_from(value).unwrap_or_default()
}

/// `(float) $model->column` of a decimal column.
pub(crate) fn float(value: &Decimal) -> f64 {
    value.to_f64().unwrap_or_default()
}

/// `(float) $model->column` of a nullable decimal column.
pub(crate) fn float_or_zero(value: Option<&Decimal>) -> f64 {
    value.map_or(0.0, float)
}
