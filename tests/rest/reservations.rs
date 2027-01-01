//! Orders created from stock another system granted, as the REST API places and shows them.

use app::sales::reservations;
use laravel::numeric::Decimal;
use laravel::testing::TestResponse;

use super::*;
use crate::contract::conforms;
use crate::support::authority::{Fault, Warehouse, WarehousePackage};

fn enabled() -> Application {
    app::testing::configure()
        .with_envs([
            ("RR_API_ENABLED", "true"),
            ("RR_API_WRITES", "true"),
            ("RR_API_SHOP", "true"),
        ])
        .with_providers(|providers| {
            providers.add(TestPaymentsServiceProvider);
            providers.add(OnlineTestPackage);
            providers.add(WarehousePackage);
        })
        .create()
}

/// A guest's cart with everything chosen, and the request that buys it.
struct Checkout {
    token: String,
    path: String,
    confirm: serde_json::Value,
}

impl Checkout {
    async fn ready(app: &Application, qty: i32) -> laravel::Result<Self> {
        support::set_config(&[("sales.checkout.shopping_cart.allow_guest_checkout", json!("1"))]).await?;
        let product = create_simple_product(json!({
            "status":{"boolean_value":true},"visible_individually":{"boolean_value":true},
            "guest_checkout":{"boolean_value":true},"price":{"float_value":10.0},
        }))
        .await?;
        let product = set_product_stock(&product, 5).await?;
        let token = guest(app).await;
        let cart = command(app.post("/api/v1/shop/carts"), &token, "cart")
            .json(json!({"currency":"USD","locale":"en"}))
            .await;
        let path = cart.assert_created().header("location").unwrap().to_owned();
        command(app.post(format!("{path}/items")), &token, "item")
            .json(json!({"expected_revision":1,"variant_id":format!("var_{}", product.id),"qty":qty}))
            .await
            .assert_ok();
        command(app.put(format!("{path}/addresses")), &token, "address")
            .json(json!({"expected_revision":2,"email":"guest@example.test","billing":{"name":"Sam Test","country":"US","state":"CA",
                "street":"21 Test St","city":"San Diego","postal_code":"92101","phone":"6195550100"}}))
            .await
            .assert_ok();
        let deliveries = request(app.get(format!("{path}/delivery-options")), &token).await;
        command(app.put(format!("{path}/delivery")), &token, "delivery")
            .json(json!({"expected_revision":3,"offer_id":deliveries.json()["items"][0]["offer_id"]}))
            .await
            .assert_ok();
        command(app.put(format!("{path}/payment")), &token, "payment")
            .json(json!({"expected_revision":4,"method":ONLINE}))
            .await
            .assert_ok();
        let quote = request(app.get(format!("{path}/quote")), &token).await.json();
        let confirm = json!({"expected_revision":5,"accepted_terms_version":quote["terms_version"],"quote_version":quote["quote_version"]});
        Ok(Self { token, path, confirm })
    }

    async fn buys(&self, app: &Application, key: &str) -> TestResponse {
        command(app.post(format!("{}/checkout", self.path)), &self.token, key)
            .json(&self.confirm)
            .await
    }
}

#[laravel::test(app=enabled)]
async fn a_purchase_is_placed_once_from_its_reservation_which_the_order_shows(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let checkout = Checkout::ready(&app, 2).await?;
    warehouse.fails([Fault::Down, Fault::Down, Fault::Down]);
    checkout
        .buys(&app, "first")
        .await
        .assert_status(409)
        .assert_json_path("code", "reservation_unavailable");

    let placed = checkout.buys(&app, "first").await;
    placed.assert_created();
    let calls = warehouse.calls().len();
    assert_eq!(
        checkout.buys(&app, "first").await.assert_created().json(),
        placed.json()
    );
    assert_eq!(warehouse.calls().len(), calls);

    let token = admin(&app, "orders:read changes:read shipments:write orders:cancel").await?;
    let url = placed.header("location").unwrap().replace("/shop/", "/admin/");
    let read = async || {
        request(app.get(format!("{url}?expand=direct")), &token)
            .await
            .assert_ok()
            .json()
    };
    let view = read().await;
    conforms("DirectOrder", &view);
    let hold = &view["pms_hold"];
    let granted = warehouse.hold(0);
    assert_eq!(hold["id"], granted.receipt.id);
    assert_eq!(hold["cart"], granted.purchase.cart);
    assert_eq!((&hold["version"], &hold["status"]), (&json!(1), &json!("held")));
    assert_eq!(hold["expires_at"], granted.receipt.expires_at);
    let line = &view["lines"][0]["id"];
    assert_eq!(
        hold["lines"],
        json!([{"id":"L1","order_line_id":line,"stock_line_id":line,"variant_id":granted.purchase.lines[0].variant_id,"qty":2}])
    );

    let prepare = async |key: &str, revision: &serde_json::Value| {
        command(app.post(format!("{url}/preparations")), &token, key)
            .json(json!({"reference":key,"expected_revision":revision,"tracking_number":"T-1","carrier":"DPD"}))
            .await
    };
    prepare("early", &view["revision"])
        .await
        .assert_status(409)
        .assert_json_path("code", "reservation_unconfirmed");
    command(app.post(format!("{url}/cancellations")), &token, "half")
        .json(
            json!({"reference":"half","expected_revision":view["revision"],"reason":"customer_request",
            "lines":[{"order_line_id":line,"qty":1}]}),
        )
        .await
        .assert_status(409)
        .assert_json_path("code", "reservation_indivisible");

    let id: u32 = view["id"].as_str().unwrap().trim_start_matches("ord_").parse()?;
    let due = Order::find_or_fail(id).await?.base_grand_total.unwrap();
    pay(id, due).await?;
    reservations::reconcile_due(10).await?;
    let confirmed = read().await;
    conforms("DirectOrder", &confirmed);
    assert_eq!(confirmed["pms_hold"]["status"], "confirmed");
    assert_eq!(confirmed["pms_hold"]["version"], 2);
    assert!(confirmed["revision"].as_i64() > view["revision"].as_i64());
    assert!(
        confirmed["allowed_actions"]
            .as_array()
            .unwrap()
            .contains(&json!("ship"))
    );
    prepare("label", &confirmed["revision"]).await.assert_created();
    Ok(())
}

async fn pay(order_id: u32, amount: Decimal) -> laravel::Result<()> {
    use app::models::sales::{Invoice, OrderTransaction};
    use laravel::model::create;
    let invoice = create!(Invoice::factory() { order_id: order_id }).await?;
    create!(OrderTransaction::factory() {
        order_id: order_id, invoice_id: invoice.id, amount: amount, r#type: "payment", payment_method: ONLINE, status: "paid",
    })
    .await?;
    Ok(())
}

#[laravel::test(app=enabled)]
async fn an_order_without_a_reservation_shows_none(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    Warehouse::current().state().covers = false;
    let placed = Checkout::ready(&app, 1).await?.buys(&app, "plain").await;
    let url = placed
        .assert_created()
        .header("location")
        .unwrap()
        .replace("/shop/", "/admin/");
    let token = admin(&app, "orders:read").await?;
    let view = request(app.get(format!("{url}?expand=direct")), &token).await.json();
    conforms("DirectOrder", &view);
    assert!(view["pms_hold"].is_null());
    Ok(())
}
