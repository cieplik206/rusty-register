//! What the storefront's templates read of the request beyond `core()`: the customer signed in
//! through the `customer` guard.

use minijinja::value::Value;

use crate::models::customer::Customer;

/// The context key the signed-in customer is kept under for the templates.
const CUSTOMER_KEY: &str = "auth.customer";

/// Remembers the customer the request acts for, for `auth()->guard('customer')` in templates.
pub fn set_customer(customer: Option<&Customer>) {
    match customer {
        Some(customer) => laravel::context::add_hidden(CUSTOMER_KEY, customer_data(customer)),
        None => laravel::context::forget_hidden(CUSTOMER_KEY),
    }
}

/// The customer as templates read it, with the `name` and `image_url` accessors.
fn customer_data(customer: &Customer) -> serde_json::Value {
    let mut data = serde_json::to_value(customer).unwrap_or_default();

    if let Some(fields) = data.as_object_mut() {
        fields.insert(
            "name".to_owned(),
            format!(
                "{} {}",
                crate::support::php::ucfirst(&customer.first_name),
                crate::support::php::ucfirst(&customer.last_name)
            )
            .into(),
        );
        fields.insert(
            "image_url".to_owned(),
            customer
                .image
                .as_deref()
                .filter(|image| !image.is_empty())
                .map(crate::support::storage::url)
                .into(),
        );
    }

    data
}

/// `auth()->guard('customer')->user()` in templates.
pub fn customer() -> Value {
    laravel::context::get_hidden::<serde_json::Value>(CUSTOMER_KEY)
        .map_or(Value::from(()), |customer| Value::from_serialize(&customer))
}
