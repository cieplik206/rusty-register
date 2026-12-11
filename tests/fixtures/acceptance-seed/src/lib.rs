//! `acceptance:seed`: what the panel's acceptance tests (tools/acceptance) need besides the demo
//! catalogue: orders paid by bank transfer and by cash on delivery, a restricted role and its
//! admin, and a role that can't see orders at all. Prints the ids it created as JSON.
//!
//! Register [`AcceptanceSeedServiceProvider`] to get the command.

use laravel::console::{Console, command};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::hash::PasswordHash;
use laravel::model::create;
use laravel::numeric::Decimal;
use rusty_register::models::sales::{Order, OrderAddress, OrderItem, OrderPayment};
use rusty_register::models::user::{Admin, PermissionType, Role};
use serde_json::json;

async fn order(method: &str, email: &str, total: i64) -> laravel::Result<Order> {
    let total = Decimal::from(total);
    let zero = Decimal::from(0);
    let order = create!(Order::factory() {
        customer_email: email.to_owned(),
        customer_first_name: "Acceptance".to_owned(),
        customer_last_name: "Customer".to_owned(),
        is_guest: true,
        grand_total: total.clone(),
        base_grand_total: total.clone(),
        sub_total: total.clone(),
        base_sub_total: total.clone(),
        sub_total_invoiced: zero.clone(),
        base_sub_total_invoiced: zero.clone(),
        grand_total_invoiced: zero.clone(),
        base_grand_total_invoiced: zero.clone(),
        sub_total_refunded: zero.clone(),
        base_sub_total_refunded: zero.clone(),
        grand_total_refunded: zero.clone(),
        base_grand_total_refunded: zero,
    })
    .await?;
    create!(OrderPayment::factory() {
        order_id: order.id,
        method: method.to_owned(),
    })
    .await?;
    create!(OrderItem::factory() {
        order_id: order.id,
        sku: format!("ACC-{}", order.id),
        r#type: "simple".to_owned(),
        name: "Acceptance item".to_owned(),
        qty_ordered: 1,
        price: total.clone(),
        base_price: total.clone(),
        total: total.clone(),
        base_total: total.clone(),
    })
    .await?;
    for address_type in [OrderAddress::ADDRESS_TYPE_BILLING, OrderAddress::ADDRESS_TYPE_SHIPPING] {
        create!(OrderAddress::factory() {
            order_id: order.id,
            email: email.to_owned(),
            address_type: address_type,
        })
        .await?;
    }
    Ok(order)
}

async fn admin(name: &str, email: &str, password: &str, role: &Role) -> laravel::Result<Admin> {
    let hash = laravel::hash::make(password).await?.into_string();
    create!(Admin {
        name: name.to_owned(),
        email: email.to_owned(),
        password: Some(PasswordHash::from(hash)),
        role_id: role.id,
        status: true,
    })
    .await
}

/// Create the orders, roles and admins the panel's acceptance tests use
#[command("acceptance:seed")]
async fn seed(console: &mut Console) -> laravel::Result<()> {
    let transfer = order("moneytransfer", "transfer@example.com", 120).await?;
    let cash = order("cashondelivery", "cash@example.com", 80).await?;

    let clerk_role = create!(Role {
        name: "Order clerk".to_owned(),
        description: Some("Sees orders; can't invoice them.".to_owned()),
        permission_type: PermissionType::Custom,
        permissions: Some(json!(["sales", "sales.orders", "sales.orders.view"])),
    })
    .await?;
    let catalog_role = create!(Role {
        name: "Catalog editor".to_owned(),
        description: Some("Works on the catalogue; sees no orders.".to_owned()),
        permission_type: PermissionType::Custom,
        permissions: Some(json!([
            "catalog",
            "catalog.products",
            "catalog.products.view",
            "catalog.products.edit"
        ])),
    })
    .await?;
    let clerk = admin("Order Clerk", "clerk@example.com", "clerk123", &clerk_role).await?;
    let editor = admin("Catalog Editor", "catalog@example.com", "catalog123", &catalog_role).await?;

    console.line(
        json!({
            "orders": { "moneytransfer": transfer.id, "cashondelivery": cash.id },
            "admins": {
                "clerk": { "id": clerk.id, "email": "clerk@example.com", "password": "clerk123" },
                "catalog": { "id": editor.id, "email": "catalog@example.com", "password": "catalog123" },
            },
        })
        .to_string(),
    );
    Ok(())
}

pub struct AcceptanceSeedServiceProvider;

impl ServiceProvider for AcceptanceSeedServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
