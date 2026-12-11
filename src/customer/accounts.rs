//! Port of the account methods of `Webkul\Customer\Repositories\CustomerRepository`.

use laravel::db;

use crate::models::customer::Customer;
use crate::models::sales::Order;

/// The morph type Bagisto records for a customer.
const CUSTOMER_TYPE: &str = "Webkul\\Customer\\Models\\Customer";

/// Reconcile unassigned shipments of orders already owned by this account in its channel.
/// Acquiring guest orders requires a shop's explicit proof of mailbox and account ownership.
pub async fn sync_new_registered_customer_information(customer: &Customer) -> laravel::Result<()> {
    let customer_id = customer.id;
    let channel_id = customer.channel_id;
    db::query!(
        "UPDATE shipments s SET customer_id = {customer_id}, customer_type = {CUSTOMER_TYPE}
         FROM orders o WHERE o.id = s.order_id AND o.customer_id = {customer_id}
         AND o.channel_id IS NOT DISTINCT FROM {channel_id} AND o.is_guest = false AND s.customer_id IS NULL"
    )
    .update()
    .await?;
    Ok(())
}

/// `haveActiveOrders($customer)`: whether an order of the customer is still pending or
/// processing.
pub async fn have_active_orders(customer: &Customer) -> laravel::Result<bool> {
    Ok(Order::query()
        .filter(Order::customer_id.eq(Some(customer.id)))
        .filter(Order::status.is_in(["pending", "processing"]))
        .count()
        .await?
        > 0)
}
