//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/Types`.

mod bundle;
mod configurable;
mod configurable_elastic_search;
mod downloadable;
mod grouped;
mod simple;
mod t_virtual;

use app::models::product::{Product, ProductAttributeValue};
use laravel::numeric::Decimal;
use serde_json::Value;

/// `$product->attribute_values`, each with its attribute loaded.
async fn attribute_values(product: &Product) -> laravel::Result<Vec<ProductAttributeValue>> {
    ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product.id))
        .with(ProductAttributeValue::attribute)
        .get()
        .await
}

/// `$values->first(fn ($av) => $av->attribute->code === $code)`.
fn value_of<'a>(values: &'a [ProductAttributeValue], code: &str) -> Option<&'a ProductAttributeValue> {
    values.iter().find(|value| value.attribute.code == code)
}

/// `(float) $decimal`: a missing value reads as zero, as PHP casts `null`.
fn float(value: Option<&Decimal>) -> f64 {
    value.and_then(Decimal::to_f64).unwrap_or_default()
}

/// A product attribute as PHP's `$product->{$code}` reads it, as text for the page assertions.
fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
