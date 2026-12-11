//! Bagisto's `Webkul\Customer` package: what the storefront does for its customers beyond their
//! models.

pub mod accounts;
pub mod captcha;
pub mod events;
pub mod passwords;

use std::sync::{Arc, PoisonError, RwLock};

use crate::models::customer::{Customer, CustomerGroup};

/// The customer the current request (or job) acts for: `auth()->guard()->user()`.
#[derive(Default)]
struct CurrentCustomer(RwLock<Option<Customer>>);

async fn current_customer_slot() -> Arc<CurrentCustomer> {
    laravel::context::once(|| async { Arc::new(CurrentCustomer::default()) }).await
}

/// Signs the customer in for the rest of the request, as the customer guard's `setUser` does.
pub async fn set_current_customer(customer: Option<Customer>) {
    // `getCartRuleQuery()` is synchronous, so it reads the group from the context.
    match customer.as_ref().and_then(|customer| customer.customer_group_id) {
        Some(group_id) => laravel::context::add_hidden(crate::cart_rule::helper::CUSTOMER_GROUP_CONTEXT_KEY, group_id),
        None => laravel::context::forget_hidden(crate::cart_rule::helper::CUSTOMER_GROUP_CONTEXT_KEY),
    }

    *current_customer_slot()
        .await
        .0
        .write()
        .unwrap_or_else(PoisonError::into_inner) = customer;
}

/// `auth()->guard()->user()`: the customer signed in for the request, if any.
pub async fn current_customer() -> Option<Customer> {
    current_customer_slot()
        .await
        .0
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Port of `Webkul\Core\Core::getGuestCustomerGroup`.
pub async fn guest_customer_group() -> laravel::Result<CustomerGroup> {
    CustomerGroup::query()
        .filter(CustomerGroup::code.eq("guest"))
        .first_or_fail()
        .await
}

/// Port of `Webkul\Customer\Repositories\CustomerRepository::getCurrentGroup`: the signed-in
/// customer's group, else the guest group.
pub async fn current_group() -> laravel::Result<CustomerGroup> {
    if let Some(group_id) = current_customer().await.and_then(|customer| customer.customer_group_id)
        && let Some(group) = CustomerGroup::find(group_id).await?
    {
        return Ok(group);
    }

    guest_customer_group().await
}
