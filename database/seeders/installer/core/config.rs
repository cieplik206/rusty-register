//! `ConfigTableSeeder`: the store-wide configuration defaults.

use laravel::db::{self, values};

use crate::seeders::installer::sync_sequences;

const NOTIFICATIONS: &str = "emails.general.notifications.emails.general.notifications";

/// Code (relative to [`NOTIFICATIONS`] unless it contains a dot) and value, in id order.
const CONFIG: [(&str, &str); 16] = [
    ("sales.checkout.shopping_cart.allow_guest_checkout", "1"),
    ("registration", "1"),
    ("customer_registration_confirmation_mail_to_admin", "0"),
    ("customer_account_credentials", "1"),
    ("new_order", "1"),
    ("new_order_mail_to_admin", "1"),
    ("new_invoice", "1"),
    ("new_invoice_mail_to_admin", "0"),
    ("new_refund", "1"),
    ("new_refund_mail_to_admin", "0"),
    ("new_shipment", "1"),
    ("new_shipment_mail_to_admin", "0"),
    ("new_inventory_source", "1"),
    ("cancel_order", "1"),
    ("cancel_order_mail_to_admin", "0"),
    ("general.design.categories.category_view", "sidebar"),
];

pub async fn seed() -> laravel::Result<()> {
    db::table("core_config").delete().await?;

    let now = laravel::now();

    let rows: Vec<_> = CONFIG
        .iter()
        .zip(1..)
        .map(|(&(code, value), id)| {
            let code = if code.contains('.') {
                code.to_owned()
            } else {
                format!("{NOTIFICATIONS}.{code}")
            };

            values! {
                id: id,
                code: code,
                value: value,
                channel_code: None::<&str>,
                locale_code: None::<&str>,
                created_at: &now,
                updated_at: &now,
            }
        })
        .collect();

    db::table("core_config").insert(rows).await?;

    sync_sequences(&["core_config"]).await
}
