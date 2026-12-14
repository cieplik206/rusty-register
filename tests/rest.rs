#![recursion_limit = "256"]
extern crate rusty_register as app;
mod support;
use app::{
    models::{
        product::{ProductInventory, ProductOrderedInventory},
        sales::Order,
    },
    sales::order_creation,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use laravel::{
    db, mail,
    testing::{TestRequest, prelude::*},
};
use serde_json::json;
use sha2::{Digest, Sha256};
use support::{
    payments::{ONLINE, OnlineTestPackage, TestPaymentsServiceProvider},
    product::{create_simple_product, default_channel, set_product_stock},
};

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
        })
        .create()
}

fn request(req: TestRequest, token: &str) -> TestRequest {
    req.header("X-Channel", "default").token(token)
}
fn command(req: TestRequest, token: &str, key: &str) -> TestRequest {
    request(req, token).header("Idempotency-Key", format!("rest-test-key-{key}"))
}

async fn admin(app: &Application, scope: &str) -> laravel::Result<String> {
    let ch = default_channel().await?.id;
    let name = hex::encode(Sha256::digest(scope.as_bytes()));
    let digest = hex::encode(Sha256::digest(b"test-client-secret"));
    db::query!("INSERT INTO rr_api_clients(name,channel_id,secret_hash,scopes,expires_at) VALUES({name},{ch},{digest},{scope},now()+interval '1 hour')").statement().await?;
    let basic = STANDARD.encode(format!("{name}:test-client-secret"));
    let response = app
        .post("/api/v1/oauth/token")
        .header("X-Channel", "default")
        .header("Authorization", format!("Basic {basic}"))
        .form([("grant_type", "client_credentials")])
        .await;
    response.assert_ok();
    Ok(response.json()["access_token"].as_str().unwrap().to_owned())
}
async fn guest(app: &Application) -> String {
    app.post("/api/v1/shop/guest-sessions")
        .header("X-Channel", "default")
        .await
        .assert_ok()
        .json()["access_token"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[laravel::test]
async fn api_defaults_to_disabled(app: Application) {
    app.get("/api/v1/admin/orders")
        .header("X-Channel", "default")
        .await
        .assert_status(404);
}

#[laravel::test(app=enabled)]
async fn scope_channel_and_revocation(app: Application) -> laravel::Result<()> {
    app.get("/api/v1/admin/orders")
        .header("X-Channel", "default")
        .await
        .assert_status(401)
        .assert_header("cache-control", "private, no-store");
    let token = admin(&app, "orders:read").await?;
    request(app.get("/api/v1/admin/orders"), &token).await.assert_ok();
    request(app.get("/api/v1/admin/orders?limit=500"), &token)
        .await
        .assert_status(422);
    request(app.get("/api/v1/admin/orders/ord_1/contact"), &token)
        .await
        .assert_status(403);
    request(app.get("/api/v1/admin/inventory/items"), &token)
        .await
        .assert_status(403);
    app.get("/api/v1/admin/orders")
        .token(&token)
        .header("X-Channel", "elsewhere")
        .await
        .assert_status(404);
    request(app.get("/api/v1/admin/orders"), &guest(&app).await)
        .await
        .assert_status(403);
    db::query!("DELETE FROM rr_api_clients WHERE scopes='orders:read'")
        .statement()
        .await?;
    request(app.get("/api/v1/admin/orders"), &token)
        .await
        .assert_status(401);
    Ok(())
}

#[laravel::test(app=enabled)]
async fn source_versions_idempotency_and_feed(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "changes:read inventory:adjust inventory:count inventory:read").await?;
    let p = set_product_stock(&create_simple_product(json!({})).await?, 10).await?;
    let list = format!("/api/v1/admin/inventory/items?variant_id=var_{}", p.id);
    let item = request(app.get(list), &token).await.assert_ok().json()["items"][0].clone();
    assert_eq!(item["on_hand"], 10);
    let item_path = format!("/api/v1/admin/inventory/items/{}", item["id"].as_str().unwrap());
    let before = request(app.get(&item_path), &token).await;
    before.assert_ok();
    let version = before.header("etag").unwrap();
    let cursor = command(app.post("/api/v1/admin/change-cursors"), &token, "start")
        .await
        .assert_ok()
        .json();
    let change = json!({"delta":-1,"reference":"damage-501","reason":"damaged"});
    let url = format!("{item_path}/movements");
    let first = command(app.post(&url), &token, "movement").json(&change).await;
    first.assert_created();
    assert_eq!(first.json()["after"], 9);
    for key in ["movement", "different"] {
        let retry = command(app.post(&url), &token, key).json(&change).await;
        retry.assert_created();
        assert_eq!(retry.json(), first.json());
    }
    request(app.get(first.header("location").unwrap()), &token)
        .await
        .assert_ok();
    command(app.post(&url), &token, "movement")
        .json(json!({"delta":2,"reference":"damage-501","reason":"damaged"}))
        .await
        .assert_status(409);
    let count = json!({"on_hand":8,"reference":"stocktake-3","reason":"stocktake","counted_at":"2026-12-14T08:30:00Z"});
    command(app.patch(&item_path), &token, "recount")
        .json(&count)
        .await
        .assert_status(428);
    command(app.patch(&item_path), &token, "recount")
        .header("If-Match", version)
        .json(&count)
        .await
        .assert_status(412);
    let after = request(app.get(&item_path), &token).await;
    let result = command(app.patch(&item_path), &token, "new-count")
        .header("If-Match", after.header("etag").unwrap())
        .json(&count)
        .await;
    result.assert_ok();
    assert_eq!(result.json()["on_hand"], 8);
    let path = format!("/api/v1/admin/inventory/availability/var_{}", p.id);
    assert_eq!(request(app.get(path), &token).await.assert_ok().json()["salable"], 8);
    let param = url::form_urlencoded::byte_serialize(cursor["cursor"].as_str().unwrap().as_bytes()).collect::<String>();
    let page = request(app.get(format!("/api/v1/admin/changes?cursor={param}")), &token).await;
    page.assert_ok();
    assert_eq!(page.json()["items"].as_array().unwrap().len(), 4);
    let stock = ProductInventory::query()
        .filter(ProductInventory::product_id.eq(p.id))
        .first_or_fail()
        .await?;
    assert_eq!(stock.qty, 8);
    Ok(())
}

#[laravel::test(app=enabled)]
async fn partial_cancellation_keeps_other_order(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "orders:read orders:cancel orders:pii inventory:read").await?;
    let p = set_product_stock(&create_simple_product(json!({})).await?, 3).await?;
    let ch = default_channel().await?.id;
    let data = json!({"channel_id":ch,"payment":{"method":"cash"},"billing_address":{},"shipping_address":{"address_type":"cart_shipping"},
 "customer_email":"private@example.test","items":[{"product_id":p.id,"type":"simple","qty_ordered":2,"sku":p.sku,"name":"Product"}]});
    let order = order_creation::create(&data).await?;
    let mut data = data.clone();
    data["items"][0]["qty_ordered"] = json!(1);
    let other = order_creation::create(&data).await?;
    let url = format!("/api/v1/admin/orders/ord_{}", order.id);
    let list = request(app.get("/api/v1/admin/orders?limit=1"), &token)
        .await
        .assert_ok()
        .json();
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    assert!(list["next_cursor"].is_string());
    let a = request(app.get(&url), &token).await.assert_ok().json();
    assert!(!a.to_string().contains("private@example.test"));
    assert_eq!(a["reservation_lines"][0]["qty_reserved"], 2);
    let line = &a["lines"][0]["id"];
    let body = json!({"expected_revision":a["revision"],"lines":[{"order_line_id":line,"qty":1}],"reason":"change","reference":"cancel-one"});
    let result = command(app.post(format!("{url}/cancellations")), &token, "cancel-one")
        .json(&body)
        .await;
    result.assert_created();
    request(app.get(result.header("location").unwrap()), &token)
        .await
        .assert_ok();
    request(
        app.get(format!("{url}/contact?order_revision={}", a["revision"])),
        &token,
    )
    .await
    .assert_status(409);
    assert_eq!(other.items().first_or_fail().await?.qty_reserved, Some(1));
    assert_eq!(
        ProductOrderedInventory::query()
            .filter(ProductOrderedInventory::product_id.eq(p.id))
            .first_or_fail()
            .await?
            .qty,
        2
    );
    Ok(())
}

#[laravel::test(app=enabled)]
async fn checkout_is_owned_revalidated_and_charged_once(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    support::set_config(&[("sales.checkout.shopping_cart.allow_guest_checkout", json!("1"))]).await?;
    let p=set_product_stock(&create_simple_product(json!({
 "status":{"boolean_value":true},"visible_individually":{"boolean_value":true},"guest_checkout":{"boolean_value":true},
 "price":{"float_value":49.90}
 })).await?,3).await?;
    let token = guest(&app).await;
    let card = app
        .get(format!("/api/v1/shop/products/prod_{}", p.id))
        .header("X-Channel", "default")
        .await;
    card.assert_ok();
    let variant = card.json()["variants"][0]["id"].clone();
    let cart = command(app.post("/api/v1/shop/carts"), &token, "new-cart")
        .json(json!({"currency":"USD","locale":"en"}))
        .await;
    cart.assert_created();
    let path = cart.header("location").unwrap();
    request(app.get(path), &guest(&app).await).await.assert_status(404);
    request(app.get(path), &token).await.assert_ok();
    let item = json!({"expected_revision":1,"variant_id":variant,"qty":2});
    let mut tampered = item.clone();
    tampered["price"] = json!(0);
    command(app.post(format!("{path}/items")), &token, "invalid")
        .json(tampered)
        .await
        .assert_status(422);
    command(app.post(format!("{path}/items")), &token, "add-item")
        .json(item)
        .await
        .assert_ok()
        .assert_json_path("revision", 2);
    let address = json!({"expected_revision":2,"email":"parcel@example.test","billing":{"name":"Sam Test","country":"US","state":"CA","street":"21 Test St",
 "city":"San Diego","postal_code":"92101","phone":"6195550100"}});
    command(app.put(format!("{path}/addresses")), &token, "billing")
        .json(address)
        .await
        .assert_ok();
    let deliveries = request(app.get(format!("{path}/delivery-options")), &token).await;
    deliveries.assert_ok();
    let offer = deliveries.json()["items"][0]["offer_id"].clone();
    command(app.put(format!("{path}/delivery")), &token, "shipping")
        .json(json!({"expected_revision":3,"offer_id":offer}))
        .await
        .assert_ok();
    let methods = request(app.get(format!("{path}/payment-options")), &token).await;
    methods.assert_ok();
    assert!(
        methods.json()["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["method"] == ONLINE)
    );
    command(app.put(format!("{path}/payment")), &token, "payment")
        .json(json!({"expected_revision":4,"method":ONLINE}))
        .await
        .assert_ok();
    let quote = request(app.get(format!("{path}/quote")), &token).await;
    quote.assert_ok();
    let quote = quote.json();
    let confirm = json!({"expected_revision":5,"accepted_terms_version":quote["terms_version"],"quote_version":quote["quote_version"]});
    let mut stale = confirm.clone();
    stale["quote_version"] = json!("0".repeat(64));
    let count = Order::query().count().await?;
    command(app.post(format!("{path}/checkout")), &token, "stale-order")
        .json(stale)
        .await
        .assert_status(409);
    assert_eq!(Order::query().count().await?, count);
    let result = command(app.post(format!("{path}/checkout")), &token, "place-order")
        .json(&confirm)
        .await;
    result.assert_created();
    let replay = command(app.post(format!("{path}/checkout")), &token, "place-order")
        .json(&confirm)
        .await;
    replay.assert_created();
    assert_eq!(result.json(), replay.json());
    assert_eq!(Order::query().count().await?, count + 1);
    let order = result.header("location").unwrap();
    let view = request(app.get(order), &token).await;
    view.assert_ok();
    assert_eq!(view.json()["total"], quote["total"]);
    assert!(view.json().get("reservation_lines").is_none());
    request(app.get(order), &guest(&app).await).await.assert_status(404);
    let attempt = format!(
        "/api/v1/shop/payment-attempts/{}",
        result.json()["payment_attempt_id"].as_str().unwrap()
    );
    request(app.get(&attempt), &token)
        .await
        .assert_ok()
        .assert_json_path("state", "action_required");
    request(app.get(attempt), &guest(&app).await).await.assert_status(404);
    assert_eq!(
        ProductOrderedInventory::query()
            .filter(ProductOrderedInventory::product_id.eq(p.id))
            .first_or_fail()
            .await?
            .qty,
        2
    );
    Ok(())
}

#[laravel::test(app=enabled)]
async fn document_writes_are_conditional_and_replayable(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "orders:read invoices:write shipments:write").await?;
    let p = set_product_stock(&create_simple_product(json!({})).await?, 4).await?;
    let stock = ProductInventory::query()
        .filter(ProductInventory::product_id.eq(p.id))
        .first_or_fail()
        .await?;
    let order=order_creation::create(&json!({"channel_id":default_channel().await?.id,"payment":{"method":"cashondelivery"},"billing_address":{},"shipping_address":{"address_type":"cart_shipping"},
 "items":[{"product_id":p.id,"type":"simple","qty_ordered":3,"sku":p.sku,"name":"Product"}]})).await?;
    let path = format!("/api/v1/admin/orders/ord_{}", order.id);
    let result = request(app.get(&path), &token).await.assert_ok().json();
    let lines = json!([{"order_line_id":result["lines"][0]["id"],"qty":1}]);
    let body = json!({"expected_revision":result["revision"],"lines":lines,"series":"default","reference":"invoice-A"});
    let created = command(app.post(format!("{path}/invoices")), &token, "invoice-A")
        .json(&body)
        .await;
    created.assert_created();
    request(app.get(created.header("location").unwrap()), &token)
        .await
        .assert_ok();
    let mut shipment = json!({"expected_revision":result["revision"],"lines":lines,"source_id":format!("src_{}",stock.inventory_source_id),"vendor_id":"vendor_0","reference":"package-A","carrier":"carrier"});
    let url = format!("{path}/shipments");
    command(app.post(&url), &token, "stale-package")
        .json(&shipment)
        .await
        .assert_status(409);
    let fresh = request(app.get(&path), &token).await.assert_ok().json();
    assert_eq!(
        fresh["revision"],
        created.json()["order_revision"],
        "invoice receipt must carry the live business revision"
    );
    shipment["expected_revision"] = created.json()["order_revision"].clone();
    let sent = command(app.post(&url), &token, "ship-A").json(&shipment).await;
    sent.assert_created();
    let retry = command(app.post(&url), &token, "ship-A").json(&shipment).await;
    retry.assert_created();
    assert_eq!(sent.json(), retry.json());
    assert_eq!(order.shipments().count().await?, 1);
    assert_eq!(ProductInventory::find_or_fail(stock.id).await?.qty, 3);
    assert_eq!(order.items().first_or_fail().await?.qty_reserved, Some(2));
    Ok(())
}
fn webhook_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("RR_API_ENABLED", "true"),
            ("RR_API_WEBHOOK_URL", "https://receiver.test/updates"),
            ("RR_API_WEBHOOK_CHANNEL", "default"),
            ("RR_API_WEBHOOK_FROM", "2020-01-01T00:00:00Z"),
            ("RR_API_WEBHOOK_SECRET", "rest-webhook-test-32-byte-secret"),
        ])
        .create()
}

#[laravel::test(app=webhook_app)]
async fn webhook_retries_signed_metadata_only(app: Application) -> laravel::Result<()> {
    use laravel::http::client;
    use ring::hmac;
    let ch = default_channel().await?.id;
    db::query!("DELETE FROM rr_api_changes").statement().await?;
    db::query!("SELECT rr_touch_resource('order',57,{ch},'order.updated')")
        .statement()
        .await?;
    let failed = client::fake().with("*", 503);
    app.command("rest:deliver").await.assert_successful();
    app.command("rest:deliver").await.assert_successful();
    failed.assert_sent_count(1);
    drop(failed);
    db::query!("UPDATE rr_api_changes SET next_attempt_at=now()")
        .statement()
        .await?;
    let http = client::fake();
    app.command("rest:deliver").await.assert_successful();
    app.command("rest:deliver").await.assert_successful();
    http.assert_sent_count(1);
    http.assert_sent(|req| {
        let stamp = req.header("x-rr-timestamp").unwrap();
        let key = hmac::Key::new(hmac::HMAC_SHA256, b"rest-webhook-test-32-byte-secret");
        let tag = hmac::sign(
            &key,
            format!("{stamp}.{}", std::str::from_utf8(req.body()).unwrap()).as_bytes(),
        );
        let event: serde_json::Value = serde_json::from_slice(req.body()).unwrap();
        event["resource_id"] == "ord_57"
            && event.as_object().unwrap().len() == 9
            && req.has_header("x-rr-signature", &format!("v1={}", hex::encode(tag.as_ref())))
    });
    assert_eq!(
        db::query!("SELECT attempts FROM rr_api_changes WHERE delivered_at IS NOT NULL")
            .scalar::<i32>()
            .await?,
        Some(2)
    );
    Ok(())
}
#[laravel::test(app=enabled)]
async fn cart_edits_reprice_and_last_removal_preserves_ownership(app: Application) -> laravel::Result<()> {
    support::shop::create_coupon_cart_rule(
        "REST10",
        json!({"action_type":"by_percent","discount_amount":10}),
        &[1, 2, 3],
    )
    .await?;
    let p=set_product_stock(&create_simple_product(json!({
 "status":{"boolean_value":true},"visible_individually":{"boolean_value":true},"guest_checkout":{"boolean_value":true},
 "price":{"float_value":49.90}
 })).await?,3).await?;
    let token = guest(&app).await;
    let cart = command(app.post("/api/v1/shop/carts"), &token, "cart-edit")
        .json(json!({"currency":"USD","locale":"en"}))
        .await;
    cart.assert_created();
    let path = cart.header("location").unwrap();
    let item = command(app.post(format!("{path}/items")), &token, "cart-add")
        .json(json!({"expected_revision":1,"variant_id":format!("var_{}",p.id),"qty":1}))
        .await;
    let line = item.assert_ok().json()["lines"][0]["id"].as_str().unwrap().to_owned();
    let edit = format!("{path}/items/{line}");
    command(app.patch(&edit), &token, "cart-patch")
        .json(json!({"expected_revision":2,"quantity":2}))
        .await
        .assert_ok()
        .assert_json_path("lines.0.qty", 2);
    let coupon = format!("{path}/coupon");
    command(app.put(&coupon), &token, "coupon-invalid")
        .json(json!({"expected_revision":3,"coupon":"INVALID"}))
        .await
        .assert_status(422);
    command(app.put(&coupon), &token, "coupon-set")
        .json(json!({"expected_revision":3,"coupon":"REST10"}))
        .await
        .assert_ok()
        .assert_json_path("coupon", "REST10");
    command(app.put(&coupon), &token, "coupon-clear")
        .json(json!({"expected_revision":4,"coupon":null}))
        .await
        .assert_ok()
        .assert_json_path("coupon", serde_json::Value::Null);
    command(app.patch(&edit), &token, "cart-remove")
        .json(json!({"expected_revision":5,"quantity":0}))
        .await
        .assert_ok()
        .assert_json_path("lines", json!([]));
    request(app.get(path), &token)
        .await
        .assert_ok()
        .assert_json_path("revision", 6);
    Ok(())
}
