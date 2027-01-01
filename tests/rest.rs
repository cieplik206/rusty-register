#![recursion_limit = "256"]
extern crate rusty_register as app;
#[path = "rest/catalog.rs"]
mod catalog;
#[path = "rest/contract.rs"]
mod contract;
#[path = "rest/reservations.rs"]
mod reservations;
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
    db::query!("INSERT INTO channels(code,default_locale_id,base_currency_id) SELECT 'other',default_locale_id,base_currency_id FROM channels WHERE code='default'").statement().await?;
    app::support::core::refresh().await?;
    app.get("/api/v1/admin/orders")
        .token(&token)
        .header("X-Channel", "other")
        .await
        .assert_status(403);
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
    let oid = order.id;
    let before = request(app.get(&url), &token).await.assert_ok().json();
    db::query!("UPDATE addresses SET city='Nowe miasto' WHERE order_id={oid}")
        .statement()
        .await?;
    request(
        app.get(format!("{url}/contact?order_revision={}", before["revision"])),
        &token,
    )
    .await
    .assert_status(409);
    let after = request(app.get(&url), &token).await.assert_ok().json();
    request(
        app.get(format!(
            "{url}/contact?expand=direct&order_revision={}",
            after["revision"]
        )),
        &token,
    )
    .await
    .assert_ok()
    .assert_json_path("billing.city", "Nowe miasto");
    assert_eq!(other.items().first_or_fail().await?.qty_reserved, Some(1));
    assert_eq!(
        ProductOrderedInventory::query()
            .filter(ProductOrderedInventory::product_id.eq(p.id))
            .first_or_fail()
            .await?
            .qty,
        2
    );
    command(app.post(format!("{url}/cancellations")),&token,"cancel-last")
        .json(json!({"expected_revision":after["revision"],"lines":[{"order_line_id":line,"qty":1}],"reason":"final","reference":"cancel-last"}))
        .await.assert_created();
    request(app.get(format!("{url}?expand=direct")), &token)
        .await
        .assert_ok()
        .assert_json_path("operational_state", "canceled");
    assert_eq!(other.items().first_or_fail().await?.qty_reserved, Some(1));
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
    let address = json!({"expected_revision":2,"invoice_requested":true,"buyer_note":"test note","email":"parcel@example.test","buyer":{"first_name":"Ada","last_name":"Guest","phone":"6195550101"},"billing":{"email":"billing@example.test","company_name":"Test LLC","vat_id":"PL5260250274","name":"Sam Test","country":"US","state":"CA","street":"21 Test St",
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
    let reader = admin(&app, "orders:read orders:pii").await?;
    let detail = order.replace("/shop/", "/admin/");
    request(app.get(format!("{detail}?expand=direct")), &reader)
        .await
        .assert_ok()
        .assert_json_path("origin", "storefront");
    request(app.get(format!("{detail}/contact?expand=direct")), &reader)
        .await
        .assert_ok()
        .assert_json_path("billing.company_name", "Test LLC")
        .assert_json_path("billing.email", "billing@example.test")
        .assert_json_path("buyer.first_name", "Ada")
        .assert_json_path("buyer.email", "parcel@example.test")
        .assert_json_path("billing.vat_id", "PL5260250274")
        .assert_json_path("buyer_note", "test note")
        .assert_json_path("invoice_requested", true);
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

#[laravel::test(app=enabled)]
async fn direct_stock_overlap_and_two_issues(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(
        &app,
        "inventory:read inventory:count orders:read orders:pii shipments:write invoices:write changes:read inventory:adjust returns:write orders:cancel",
    )
    .await?;
    let p = set_product_stock(&create_simple_product(json!({"sku":"001-A"})).await?, 10).await?;
    let cursor = command(app.post("/api/v1/admin/change-cursors"), &token, "start")
        .await
        .assert_ok()
        .json();
    let item = request(
        app.get(format!("/api/v1/admin/inventory/items?sku={}&expand=direct", p.sku)),
        &token,
    )
    .await
    .assert_ok()
    .json()["items"][0]
        .clone();
    let path = format!("/api/v1/admin/inventory/items/{}", item["id"].as_str().unwrap());
    let before = request(app.get(&path), &token).await;
    let order=order_creation::create(&json!({"origin":"storefront","order_locale":"pl","channel_id":default_channel().await?.id,
        "payment":{"method":"cashondelivery"},"order_currency_code":"PLN","base_currency_code":"PLN",
        "grand_total":"35.10","base_grand_total":"35.10","discount_amount":"2","tax_amount":"6.10","coupon_code":"TEST",
        "shipping_amount_incl_tax":"12.50","shipping_tax_amount":"1.50",
        "billing_address":{"company_name":"Test","vat_id":"5260250274","address":"Testowa\n5\n2","additional":{"invoice_requested":true,"buyer_note":"uwaga"}},
        "shipping_address":{"address_type":"cart_shipping","first_name":"Sam"},
        "items":[{"product_id":p.id,"type":"simple","qty_ordered":2,"price":"10","price_incl_tax":"12.30","total":"20","total_incl_tax":"24.60","tax_percent":"23","tax_amount":"4.60","discount_amount":"2","sku":p.sku,"name":"Product"}]})).await?;
    let url = format!("/api/v1/admin/orders/ord_{}", order.id);
    let read = format!("{url}?expand=direct");
    let view = request(app.get(&read), &token).await.assert_ok().json();
    assert_eq!(view["origin"], "storefront");
    assert_eq!(view["lines"][0]["amounts"]["final_gross"]["amount_minor"], 2260);
    assert_eq!(view["totals"]["difference_minor"], 0);
    assert!(!view.to_string().contains("5260250274"));
    let contact = request(
        app.get(format!(
            "{url}/contact?expand=direct&order_revision={}",
            view["revision"]
        )),
        &token,
    )
    .await
    .assert_ok()
    .json();
    assert_eq!(contact["billing"]["vat_id"], "5260250274");
    assert_eq!(contact["billing"]["apartment_number"], "2");
    assert_eq!(contact["shipping"]["first_name"], "Sam");
    assert_eq!(contact["invoice_requested"], true);
    let reservations = format!("/api/v1/admin/inventory/variants/var_{}/reservations", p.id);
    let list = request(app.get(&reservations), &token).await.assert_ok().json();
    assert_eq!(list["tracked"], 2);
    assert_eq!(list["items"][0]["order_id"], view["id"]);
    assert_eq!(list["availability"]["salable"], 8);
    command(app.patch(&path),&token,"stale-count").header("If-Match",before.header("etag").unwrap())
        .json(json!({"on_hand":10,"availability_revision":item["availability_revision"],"reference":"old","reason":"sync","counted_at":"2026-12-15T10:00:00Z"}))
        .await.assert_status(412).assert_json_path("code","availability_revision_changed");
    let prepared=command(app.post(format!("{url}/preparations")),&token,"label").json(json!({
        "reference":"label","expected_revision":view["revision"],"tracking_number":"TRACK-1","carrier":"DPD","service":"standard","tracking_url":"https://example.test/1"
    })).await.assert_created().json();
    let mut revision = prepared["order_revision"].clone();
    assert_eq!(
        request(app.get(&reservations), &token).await.assert_ok().json()["availability"]["on_hand"],
        10
    );
    for stage in ["accepted", "picking", "packed", "ready"] {
        let result = command(app.post(format!("{url}/fulfillment")), &token, stage)
            .json(json!({"stage":stage,"reference":stage,"expected_revision":revision}))
            .await
            .assert_created()
            .json();
        revision = result["order_revision"].clone();
    }
    for n in 1..=2 {
        let current = request(app.get(&read), &token).await.assert_ok().json();
        let reference = format!("issue-{n}");
        let mut body = json!({"expected_revision":current["revision"],"lines":[{"order_line_id":view["lines"][0]["id"],"qty":1}],
            "reference":reference,"source_id":item["source_id"],"vendor_id":"vendor_0","carrier":"DPD","tracking_number":format!("TRACK-{n}")});
        if n == 1 {
            body["preparation_reference"] = json!("label");
        }
        command(app.post(format!("{url}/shipments")), &token, &reference)
            .json(&body)
            .await
            .assert_created();
        let proof = request(
            app.get(format!("/api/v1/admin/operations?reference={reference}")),
            &token,
        )
        .await
        .assert_ok()
        .json();
        assert_eq!(proof["result"]["reference"], reference);
        let packages = request(app.get(format!("{url}/shipments?reference={reference}")), &token)
            .await
            .assert_ok()
            .json();
        let package = &packages["items"][0];
        assert_eq!(package["tracking_number"], format!("TRACK-{n}"));
        assert!(package["dispatched_at"].is_null());
        let ship = package["id"].as_str().unwrap();
        assert_eq!(
            request(app.get(format!("{url}/shipments/{ship}?expand=direct")), &token)
                .await
                .assert_ok()
                .json(),
            *package
        );
        revision = packages["order_revision"].clone();
        for stage in ["dispatched", "delivered"] {
            let key = format!("{stage}-{n}");
            revision = command(app.post(format!("{url}/fulfillment")), &token, &key)
                .json(json!({"stage":stage,"shipment_id":ship,"reference":key,"expected_revision":revision}))
                .await
                .assert_created()
                .json()["order_revision"]
                .clone();
        }

        if n == 1 {
            command(app.post(format!("{url}/cancellations")),&token,"too-late")
                .json(json!({"reference":"too-late","expected_revision":revision,"reason":"late","lines":[{"order_line_id":view["lines"][0]["id"],"qty":1}]}))
                .await.assert_status(409);
        }
        let status = request(app.get(&reservations), &token).await.assert_ok().json();
        assert_eq!(status["availability"]["salable"], 8);
        assert_eq!(status["tracked"], 2 - n);
    }
    let fresh = request(app.get(&read), &token).await.assert_ok().json();
    assert_eq!(fresh["operational_state"], "delivered");

    let oid = order.id;
    let line_id = order.items().first_or_fail().await?.id;
    let rid = db::query!("INSERT INTO rma(order_id) VALUES({oid}) RETURNING id")
        .scalar::<u32>()
        .await?
        .unwrap();
    db::query!("INSERT INTO rma_items(rma_id,order_item_id,quantity,resolution) VALUES({rid},{line_id},1,'refund')")
        .statement()
        .await?;
    let returns = format!("{url}/returns");
    let rma = request(app.get(&returns), &token).await.assert_ok().json();
    let claim = &rma["items"][0];
    assert_eq!(claim["history"][0]["kind"], "status");
    let choice=command(app.post(format!("{url}/return-decisions")),&token,"decide")
        .json(json!({"reference":"decide","expected_revision":rma["order_revision"],"return_id":claim["id"],"decision":"accepted"}))
        .await.assert_created().json();
    let stock = request(app.get(format!("{path}?expand=direct")), &token)
        .await
        .assert_ok()
        .json();
    assert_eq!(stock["on_hand"], 8);
    let mut restock = json!({"reference":"restock","expected_revision":choice["order_revision"],"return_id":claim["id"],
        "return_line_id":claim["lines"][0]["id"],"qty":1,"item_id":item["id"],"item_revision":stock["revision"],"availability_revision":stock["availability_revision"]});
    for _ in 0..2 {
        command(app.post(format!("{url}/restocks")), &token, "restock")
            .json(&restock)
            .await
            .assert_created();
    }
    let history = request(app.get(&returns), &token).await.assert_ok().json();
    assert_eq!(history["items"][0]["history"][2]["kind"], "restock");
    restock["reference"] = json!("duplicate");
    restock["expected_revision"] = history["order_revision"].clone();
    command(app.post(format!("{url}/restocks")), &token, "duplicate")
        .json(&restock)
        .await
        .assert_status(409)
        .assert_json_path("code", "invalid_quantity");
    request(app.get(&path), &token)
        .await
        .assert_ok()
        .assert_json_path("on_hand", 9);
    let param = url::form_urlencoded::byte_serialize(cursor["cursor"].as_str().unwrap().as_bytes()).collect::<String>();
    let changes = request(
        app.get(format!("/api/v1/admin/changes?cursor={param}&expand=direct")),
        &token,
    )
    .await
    .assert_ok()
    .json();
    assert!(
        changes["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["resource_id"] == view["id"] && e["origin"] == "storefront")
    );
    Ok(())
}

#[laravel::test(app=enabled)]
async fn confirmed_transactions_are_distinct_from_attempts_and_reports(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "orders:read").await?;
    for method in [
        "paynow",
        "paynow_blik",
        "paynow_card",
        "paynow_transfer",
        "przelewy24",
        "inpost_pay",
        "moneytransfer",
        "cashondelivery",
    ] {
        let order=order_creation::create(&json!({"channel_id":default_channel().await?.id,"payment":{"method":method},"billing_address":{},
            "grand_total":"10","base_grand_total":"40","order_currency_code":"EUR","base_currency_code":"PLN","items":[]})).await?;
        let id = order.id;
        let path = format!("/api/v1/admin/orders/ord_{id}/transactions");
        db::query!("INSERT INTO rr_api_attempts(order_id,owner_key,state) VALUES({id},'owner','failed')")
            .statement()
            .await?;
        request(app.get(&path), &token)
            .await
            .assert_ok()
            .assert_json_path("paid.amount_minor", 0);
        if method == "cashondelivery" {
            for _ in 0..2 {
                app::sales::outbox::external(
                    id,
                    "payment.confirmed",
                    "cod",
                    json!({"amount":"10","currency":"EUR","method":method}),
                    laravel::now().timestamp(),
                )
                .await?;
            }
            request(app.get(&path), &token)
                .await
                .assert_ok()
                .assert_json_path("paid.amount_minor", 1000);
        } else {
            let invoice = db::query!(
                "INSERT INTO invoices(order_id,increment_id,state) VALUES({id},{method},'paid') RETURNING id"
            )
            .scalar::<u32>()
            .await?
            .unwrap();
            let provider = if method.starts_with("paynow") { "paynow" } else { method };
            for state in ["failed", "paid", "paid"] {
                db::query!("INSERT INTO order_transactions(transaction_id,status,type,payment_method,amount,invoice_id,order_id,created_at,updated_at) VALUES('remote',{state},{provider},{method},20,{invoice},{id},now()-interval '1 minute',now())").statement().await?;
            }
            let response = request(app.get(&path), &token).await.assert_ok().json();
            assert_eq!(response["paid"]["amount_minor"], 500);
            assert_eq!(response["outstanding"]["amount_minor"], 500);
            let confirmed = response["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["confirmed_payment"] == true)
                .unwrap();
            assert_eq!(confirmed["provider"], provider);
            assert_eq!(confirmed["method"], method);
            assert_eq!(confirmed["operator_transaction_id"], "remote");
            assert_eq!(confirmed["base_amount"]["amount_minor"], 2000);
            assert_eq!(confirmed["amount"]["currency"], "EUR");
            assert_eq!(confirmed["base_amount"]["currency"], "PLN");
            assert!(confirmed["created_at"].is_string());
            assert!(confirmed["confirmed_at"].is_string());
            assert_ne!(confirmed["created_at"], confirmed["confirmed_at"]);
            assert_eq!(
                response["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|v| v["confirmed_payment"] == true)
                    .count(),
                1
            );
        }
        app::sales::outbox::external(
            id,
            "refund.completed",
            "refund",
            json!({"amount":"2","currency":"EUR","method":method,"original_transaction_id":"remote"}),
            laravel::now().timestamp(),
        )
        .await?;
        request(app.get(&path), &token)
            .await
            .assert_ok()
            .assert_json_path("refunded.amount_minor", 200);
    }
    Ok(())
}

#[laravel::test(app=enabled)]
async fn goods_leave_only_when_exactly_the_amount_due_was_kept(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "inventory:read orders:read shipments:write").await?;
    let p = set_product_stock(&create_simple_product(json!({})).await?, 10).await?;
    let source = request(app.get(format!("/api/v1/admin/inventory/items?sku={}", p.sku)), &token)
        .await
        .assert_ok()
        .json()["items"][0]["source_id"]
        .clone();
    // What the customer paid and got back, the payment state, and what stops the goods.
    for (n, (paid, returned, state, refusal)) in [
        (vec![9], 0, "partially_paid", Some("shipment_unavailable")),
        (vec![10], 0, "paid", None),
        (vec![10, 10], 0, "paid", Some("overpayment_unsettled")),
        (vec![10, 10], 10, "paid", None),
        (vec![10], 1, "partially_refunded", Some("shipment_unavailable")),
        (vec![10], 10, "refunded", Some("shipment_unavailable")),
    ]
    .into_iter()
    .enumerate()
    {
        let order = order_creation::create(&json!({"origin":"storefront","channel_id":default_channel().await?.id,
            "payment":{"method":"online"},"order_currency_code":"PLN","base_currency_code":"PLN","grand_total":"10","base_grand_total":"10",
            "billing_address":{},"shipping_address":{"address_type":"cart_shipping","first_name":"Sam"},
            "items":[{"product_id":p.id,"type":"simple","qty_ordered":1,"price":"10","total":"10","base_total":"10","sku":p.sku,"name":"Product"}]}))
        .await?;
        let id = order.id;
        let invoice =
            db::query!("INSERT INTO invoices(order_id,increment_id,state) VALUES({id},{id}::text,'paid') RETURNING id")
                .scalar::<u32>()
                .await?
                .unwrap();
        let entries = paid
            .iter()
            .map(|a| ("payment", *a))
            .chain((returned > 0).then_some(("refund", returned)));
        for (i, (kind, amount)) in entries.enumerate() {
            let reference = format!("op-{n}-{i}");
            db::query!("INSERT INTO order_transactions(transaction_id,status,type,payment_method,amount,invoice_id,order_id,created_at,updated_at) VALUES({reference},'paid',{kind},'online',{amount},{invoice},{id},now(),now())")
                .statement()
                .await?;
        }
        let url = format!("/api/v1/admin/orders/ord_{id}");
        let view = request(app.get(format!("{url}?expand=direct")), &token)
            .await
            .assert_ok()
            .json();
        assert_eq!(view["payment_state"], state, "case {n}");
        let offered = view["allowed_actions"].as_array().unwrap().contains(&json!("ship"));
        assert_eq!(offered, refusal.is_none(), "case {n}");
        let reference = format!("net-{n}");
        let sent = command(app.post(format!("{url}/shipments")), &token, &reference)
            .json(
                json!({"expected_revision":view["revision"],"lines":[{"order_line_id":view["lines"][0]["id"],"qty":1}],
                "reference":reference,"source_id":source,"vendor_id":"vendor_0","carrier":"DPD","tracking_number":"T"}),
            )
            .await;
        match refusal {
            Some(code) => sent.assert_status(409).assert_json_path("code", code),
            None => sent.assert_created(),
        };
    }
    Ok(())
}

#[laravel::test(app=enabled)]
async fn promotional_price_is_indexed_and_applied_to_cart(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "products:read prices:write changes:read orders:read").await?;
    let p = set_product_stock(
        &create_simple_product(json!({"price":{"float_value":100},"status":{"boolean_value":true},
      "visible_individually":{"boolean_value":true},"guest_checkout":{"boolean_value":true}}))
        .await?,
        10,
    )
    .await?;
    let pid = p.id;
    db::query!("INSERT INTO attributes(code,admin_name,type) VALUES('ean','EAN','text') ON CONFLICT(code) DO NOTHING")
        .statement()
        .await?;
    db::query!("INSERT INTO product_attribute_values(product_id,attribute_id,text_value) SELECT {pid},id,'0001234567890' FROM attributes WHERE code='ean'").statement().await?;
    let old=order_creation::create(&json!({"origin":"storefront","channel_id":default_channel().await?.id,"payment":{"method":"cashondelivery"},
        "order_currency_code":"USD","base_currency_code":"USD","grand_total":"100","base_grand_total":"100","billing_address":{},
        "items":[{"product_id":pid,"type":"simple","qty_ordered":1,"price":100,"total":100,"sku":p.sku,"name":"Product"}]})).await?;
    let url = format!("/api/v1/admin/products/prod_{}", p.id);
    request(app.get("/api/v1/admin/products?ean=0001234567890"), &token)
        .await
        .assert_ok()
        .assert_json_path("items.0.sku", p.sku.clone());
    let page = request(app.get(format!("/api/v1/admin/products?sku={}", p.sku)), &token)
        .await
        .assert_ok()
        .json();
    let product = &page["items"][0];
    assert_eq!(product["price"]["amount_minor"], 10000);
    let mut body = json!({"expected_revision":product["revision"],"reference":"promotion","currency":"USD","price_minor":12500,
        "special_minor":7500,"special_from":"2020-01-01","special_to":"2099-12-31"});
    let patch = format!("{url}/prices");
    command(app.patch(&patch), &token, "promotion")
        .json(&body)
        .await
        .assert_ok();
    let changed = request(app.get(&url), &token).await.assert_ok().json();
    let previous = request(
        app.get(format!("/api/v1/admin/orders/ord_{}?expand=direct", old.id)),
        &token,
    )
    .await
    .assert_ok()
    .json();
    assert_eq!(previous["lines"][0]["amounts"]["unit_net"]["amount_minor"], 10000);
    assert_eq!(previous["lines"][0]["ean"], "0001234567890");
    assert_eq!(changed["price"]["amount_minor"], 12500);
    assert_eq!(changed["special_price"]["amount_minor"], 7500);
    assert_eq!(changed["group_prices"][0]["effective"]["amount_minor"], 7500);
    body["reference"] = json!("stale");
    command(app.patch(&patch), &token, "stale")
        .json(&body)
        .await
        .assert_status(409)
        .assert_json_path("code", "product_revision_changed");
    let shopper = guest(&app).await;
    let cart = command(app.post("/api/v1/shop/carts"), &shopper, "cart-price")
        .json(json!({"currency":"USD","locale":"en"}))
        .await;
    let path = cart.assert_created().header("location").unwrap();
    command(app.post(format!("{path}/items")), &shopper, "cart-add")
        .json(json!({"expected_revision":1,"variant_id":product["variant_id"],"qty":1}))
        .await
        .assert_ok()
        .assert_json_path("lines.0.line_gross.amount_minor", 7500);
    Ok(())
}

#[laravel::test(app=enabled)]
async fn feed_replays_an_interleaved_purchase_and_expires(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "orders:read changes:read").await?;
    let data = json!({"origin":"storefront","channel_id":default_channel().await?.id,"payment":{"method":"cash"},"billing_address":{},"items":[]});
    order_creation::create(&data).await?;
    order_creation::create(&data).await?;
    let start = command(app.post("/api/v1/admin/change-cursors"), &token, "snapshot")
        .await
        .assert_ok()
        .json();
    let url = "/api/v1/admin/orders?origin=storefront&expand=direct&limit=1";
    let first = request(app.get(url), &token).await.assert_ok().json();
    let new = order_creation::create(&data).await?;
    let encode = |v: &serde_json::Value| {
        url::form_urlencoded::byte_serialize(v.as_str().unwrap().as_bytes()).collect::<String>()
    };
    let second = format!("{url}&cursor={}", encode(&first["next_cursor"]));
    let page = request(app.get(&second), &token).await.assert_ok().json();
    assert_ne!(page["items"][0]["id"], first["items"][0]["id"]);
    let feed = format!(
        "/api/v1/admin/changes?expand=direct&limit=1&cursor={}",
        encode(&start["cursor"])
    );
    let change = request(app.get(&feed), &token).await.assert_ok().json();
    assert_eq!(change["items"][0]["resource_id"], format!("ord_{}", new.id));
    let replay = request(app.get(&feed), &token).await.assert_ok().json();
    assert_eq!(change["items"], replay["items"]);
    app.travel_to(laravel::now() + laravel::time::SignedDuration::from_hours(31 * 24));
    request(app.get(&feed), &token)
        .await
        .assert_status(410)
        .assert_json_path("code", "cursor_expired");
    Ok(())
}

#[laravel::test(app=enabled)]
async fn settlement_without_vat_preserves_two_same_sku_lines(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "orders:read orders:cancel shipments:write invoices:write").await?;
    let p = set_product_stock(&create_simple_product(json!({})).await?, 4).await?;
    let item = json!({"product_id":p.id,"type":"simple","qty_ordered":1,"price":10,"total":10,"sku":"0001-A","name":"Product"});
    let order=order_creation::create(&json!({"origin":"storefront","channel_id":default_channel().await?.id,"payment":{"method":"cashondelivery"},
        "order_currency_code":"USD","base_currency_code":"USD","grand_total":"20","base_grand_total":"20",
        "billing_address":{"additional":{"invoice_requested":false}},"shipping_address":{"address_type":"cart_shipping"},"items":[item,item]})).await?;
    let url = format!("/api/v1/admin/orders/ord_{}", order.id);
    let read = format!("{url}?expand=direct");
    let view = request(app.get(&read), &token).await.assert_ok().json();
    assert_eq!(view["invoice_requested"], false);
    assert_eq!(view["lines"][0]["sku"], "0001-A");
    assert_ne!(view["lines"][0]["id"], view["lines"][1]["id"]);
    let lines =
        json!([{"order_line_id":view["lines"][0]["id"],"qty":1},{"order_line_id":view["lines"][1]["id"],"qty":1}]);
    let stock = ProductInventory::query()
        .filter(ProductInventory::product_id.eq(p.id))
        .first_or_fail()
        .await?;
    command(app.post(format!("{url}/shipments")),&token,"issue-all")
        .json(json!({"expected_revision":view["revision"],"reference":"issue-all","source_id":format!("src_{}",stock.inventory_source_id),
            "vendor_id":"vendor_0","carrier":"DPD","tracking_number":"0001","lines":lines})).await.assert_created();
    app::sales::outbox::external(
        order.id,
        "payment.confirmed",
        "cod",
        json!({"amount":"20","currency":"USD","method":"cashondelivery"}),
        laravel::now().timestamp(),
    )
    .await?;
    let ready = request(app.get(&read), &token).await.assert_ok().json();
    assert_eq!(ready["payment_state"], "paid");
    command(app.post(format!("{url}/invoices")), &token, "settle")
        .json(json!({"expected_revision":ready["revision"],"reference":"settle","series":"default","lines":lines}))
        .await
        .assert_created();
    let closed = request(app.get(&read), &token).await.assert_ok().json();
    assert_eq!(closed["status"], "completed");
    assert_eq!(closed["document_ids"], json!([]));
    assert_eq!(closed["lines"][1]["qty_invoiced"], 1);
    Ok(())
}

#[laravel::test(app=enabled)]
async fn direct_order_describes_its_buyer_delivery_and_the_variant_sold(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "orders:read").await?;
    let product = set_product_stock(&create_simple_product(json!({})).await?, 5).await?;
    let customer = db::query!(
        "INSERT INTO customers(first_name,last_name,email) VALUES('Ada','Test','ada@example.test') RETURNING id"
    )
    .scalar::<u32>()
    .await?
    .unwrap();
    let size = db::query!("SELECT id FROM attributes WHERE code='size'")
        .scalar::<u32>()
        .await?
        .unwrap();
    let option =
        db::query!("INSERT INTO attribute_options(attribute_id,admin_name) VALUES({size},'38 PL') RETURNING id")
            .scalar::<i32>()
            .await?
            .unwrap();
    let pid = product.id;
    db::query!("DELETE FROM product_attribute_values WHERE product_id={pid} AND attribute_id={size}")
        .delete()
        .await?;
    let key = format!("{pid}|{size}");
    db::query!("INSERT INTO product_attribute_values(product_id,attribute_id,integer_value,unique_id) VALUES({pid},{size},{option},{key})")
        .insert()
        .await?;

    let item =
        json!({"product_id":pid,"type":"simple","qty_ordered":1,"price":10,"total":10,"sku":"A-38","name":"Product"});
    let account = order_creation::create(&json!({"origin":"storefront","channel_id":default_channel().await?.id,
        "payment":{"method":"cashondelivery"},"order_currency_code":"USD","base_currency_code":"USD","grand_total":"10","base_grand_total":"10",
        "is_guest":false,"customer_id":customer,"shipping_method":"flatrate_flatrate","shipping_title":"Flat Rate",
        "billing_address":{},"shipping_address":{"address_type":"cart_shipping"},"items":[item]}))
    .await?;
    let id = account.id;
    db::query!("UPDATE orders SET expected_delivery_on='2027-01-04' WHERE id={id}")
        .update()
        .await?;
    // The sale keeps its size when the catalog renames it.
    db::query!("UPDATE attribute_options SET admin_name='40 PL' WHERE id={option}")
        .update()
        .await?;

    let path = format!("/api/v1/admin/orders/ord_{id}?expand=direct");
    let view = request(app.get(&path), &token).await.assert_ok().json();
    assert_eq!(
        view["customer"],
        json!({"type":"account","id":format!("cus_{customer}")})
    );
    assert_eq!(view["currency"], "USD");
    assert_eq!(view["base_currency"], "USD");
    assert_eq!(
        view["delivery"],
        json!({"method":"flatrate_flatrate","carrier":"flatrate","title":"Flat Rate","pickup_point":null,"expected_on":"2027-01-04"})
    );
    assert_eq!(view["lines"][0]["size"], "38 PL");
    assert_eq!(view["lines"][0]["color"], json!(null));
    let plain = request(app.get(format!("/api/v1/admin/orders/ord_{id}")), &token)
        .await
        .assert_ok()
        .json();
    assert!(plain.get("customer").is_none() && plain.get("delivery").is_none());

    let guest = order_creation::create(&json!({"origin":"storefront","channel_id":default_channel().await?.id,"is_guest":true,
        "payment":{"method":"cashondelivery"},"order_currency_code":"USD","billing_address":{},"grand_total":"0","items":[]}))
    .await?;
    let view = request(
        app.get(format!("/api/v1/admin/orders/ord_{}?expand=direct", guest.id)),
        &token,
    )
    .await
    .assert_ok()
    .json();
    assert_eq!(view["customer"], json!({"type":"guest","id":null}));
    assert_eq!(
        view["base_currency"],
        json!(null),
        "an unrecorded currency stays unknown"
    );
    assert_eq!(view["delivery"], json!(null));
    Ok(())
}

#[laravel::test(app=enabled)]
async fn only_sales_of_known_origin_offer_and_accept_operations(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "orders:read orders:cancel shipments:write invoices:write").await?;
    let product = set_product_stock(&create_simple_product(json!({})).await?, 5).await?;
    let item = json!({"product_id":product.id,"type":"simple","qty_ordered":1,"price":10,"total":10,"sku":"A","name":"Product"});
    let order = order_creation::create(&json!({"origin":"storefront","channel_id":default_channel().await?.id,
        "payment":{"method":"cashondelivery"},"order_currency_code":"USD","base_currency_code":"USD","grand_total":"10","base_grand_total":"10",
        "billing_address":{},"shipping_address":{"address_type":"cart_shipping"},"items":[item]}))
    .await?;
    let id = order.id;
    let url = format!("/api/v1/admin/orders/ord_{id}");
    let read = format!("{url}?expand=direct");
    let view = request(app.get(&read), &token).await.assert_ok().json();
    assert_eq!(view["allowed_actions"], json!(["cancel", "ship", "invoice"]));

    for (origin, code) in [("unknown", "unknown_origin"), ("historical", "historical_order")] {
        db::query!("UPDATE orders SET origin={origin} WHERE id={id}")
            .update()
            .await?;
        let view = request(app.get(&read), &token).await.assert_ok().json();
        assert_eq!(view["origin"], origin);
        assert_eq!(view["allowed_actions"], json!([]));
        command(app.post(format!("{url}/cancellations")), &token, origin)
            .json(
                json!({"expected_revision":view["revision"],"reference":origin,"reason":"test",
                "lines":[{"order_line_id":view["lines"][0]["id"],"qty":1}]}),
            )
            .await
            .assert_status(409)
            .assert_json_path("code", code);
        request(app.get(format!("/api/v1/admin/orders?origin={origin}")), &token)
            .await
            .assert_ok()
            .assert_json_path("items.0.id", format!("ord_{id}"));
    }
    request(app.get("/api/v1/admin/orders?origin=storefront"), &token)
        .await
        .assert_ok()
        .assert_json_path("items", json!([]));
    Ok(())
}

#[laravel::test]
async fn imported_orders_stay_read_only_and_silent_after_the_import(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let product = set_product_stock(&create_simple_product(json!({})).await?, 5).await?;
    let item = json!({"product_id":product.id,"type":"simple","qty_ordered":1,"price":10,"total":10,"sku":"A","name":"Product"});
    let order = app::sales::outbox::historical(async || {
        order_creation::create(&json!({"origin":"storefront","channel_id":default_channel().await?.id,"payment":{"method":"cashondelivery"},
            "order_currency_code":"USD","base_currency_code":"USD","grand_total":"10","base_grand_total":"10",
            "billing_address":{},"shipping_address":{"address_type":"cart_shipping"},"items":[item]}))
        .await
    })
    .await?;
    let id = order.id;
    assert!(!order.can_ship().await? && !order.can_invoice().await? && !order.can_refund().await?);
    assert!(!app::sales::orders::cancel(&order).await?);
    let invoice = app::sales::invoices::create(
        app::sales::invoices::NewInvoice {
            order_id: id,
            invoice: app::sales::invoices::NewInvoiceItems {
                items: vec![(order.items().first_or_fail().await?.id, 1)],
            },
        },
        None,
        None,
    )
    .await;
    assert!(
        invoice.is_err(),
        "settling an imported order would take its money twice"
    );

    db::query!("UPDATE orders SET status='processing' WHERE id={id}")
        .update()
        .await?;
    let invoice =
        db::query!("INSERT INTO invoices(order_id,increment_id,state) VALUES({id},'old-1','paid') RETURNING id")
            .scalar::<u32>()
            .await?;
    db::query!("INSERT INTO order_transactions(transaction_id,status,type,payment_method,amount,invoice_id,order_id,created_at,updated_at) VALUES('old','paid','online','online',10,{invoice},{id},now(),now())")
        .insert()
        .await?;
    let events = db::query!("SELECT count(*) FROM order_events WHERE order_id={id}")
        .scalar::<i64>()
        .await?;
    assert_eq!(events, Some(0));
    Ok(())
}

#[laravel::test(app=enabled)]
async fn direct_amounts_reconcile_when_a_discount_is_taken_off_a_gross_price(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "orders:read").await?;
    let product = set_product_stock(&create_simple_product(json!({})).await?, 20).await?;
    // Three pieces of 99.99 gross less 40.00 gross, once taxed after the discount and once, as an
    // import may record it, with the net of the undiscounted price. The delivery contains tax too.
    for (net, tax) in [("251.3698", "48.6002"), ("243.8780", "48.6002")] {
        let item = json!({"product_id":product.id,"type":"simple","qty_ordered":3,"price":"81.2927","base_price":"81.2927",
            "price_incl_tax":"99.99","base_price_incl_tax":"99.99","total":net,"base_total":net,"total_incl_tax":"299.97",
            "base_total_incl_tax":"299.97","discount_amount":"40","base_discount_amount":"40","tax_percent":"23",
            "tax_amount":tax,"base_tax_amount":tax,"sku":"A","name":"Product"});
        let order = order_creation::create(&json!({"origin":"storefront","channel_id":default_channel().await?.id,
            "payment":{"method":"cashondelivery"},"order_currency_code":"PLN","base_currency_code":"PLN",
            "grand_total":"274.97","base_grand_total":"274.97","discount_amount":"40","base_discount_amount":"40",
            "tax_amount":"51.4051","base_tax_amount":"51.4051","shipping_method":"flatrate_flatrate","shipping_amount":"12.1951",
            "base_shipping_amount":"12.1951","shipping_amount_incl_tax":"15","base_shipping_amount_incl_tax":"15",
            "shipping_tax_amount":"2.8049","base_shipping_tax_amount":"2.8049",
            "billing_address":{},"shipping_address":{"address_type":"cart_shipping"},"items":[item]}))
        .await?;
        let path = format!("/api/v1/admin/orders/ord_{}?expand=direct", order.id);
        let view = request(app.get(&path), &token).await.assert_ok().json();
        for (line, totals) in [("amounts", "totals"), ("base_amounts", "base_totals")] {
            let minor = |amount: &str| view["lines"][0][line][amount]["amount_minor"].clone();
            assert_eq!(minor("final_gross"), 25_997);
            assert_eq!(minor("vat"), 4_860);
            assert_eq!(minor("final_net"), 21_137);
            let totals = &view[totals];
            assert_eq!(totals["delivery_vat"]["amount_minor"], 280);
            for zero in ["difference_minor", "unallocated_discount_minor"] {
                assert_eq!(totals[zero], 0, "{zero}");
            }
            // 48.60 and 2.80 rounded apart are a grosz short of 51.4051 rounded once.
            assert_eq!(totals["vat_difference_minor"], 1);
        }
    }
    Ok(())
}

fn app_with_attempts() -> Application {
    app::testing::configure()
        .with_envs([("RR_API_ENABLED", "true")])
        .with_providers(|providers| {
            providers.add(TestPaymentsServiceProvider);
            providers.add(PaymentsWithAttempts);
        })
        .create()
}

struct PaymentsWithAttempts;
impl laravel::foundation::ServiceProvider for PaymentsWithAttempts {
    fn register(&self, app: &mut laravel::container::Registrar) {
        use app::payment::gateways::{Attempt, register_attempts};
        register_attempts(app, "testpay", |order| {
            Box::pin(async move {
                Ok(vec![Attempt {
                    id: format!("testpay_{order}"),
                    state: "rejected".into(),
                    operator_id: Some("OP-1".into()),
                    created_at: "2026-12-31T10:00:00Z".parse()?,
                }])
            })
        });
    }
}

#[laravel::test(app=app_with_attempts)]
async fn attempts_a_payment_package_kept_are_reported_without_counting_as_paid(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, "orders:read").await?;
    let order = order_creation::create(&json!({"origin":"storefront","channel_id":default_channel().await?.id,
        "payment":{"method":"cashondelivery"},"order_currency_code":"PLN","base_currency_code":"PLN","grand_total":"10",
        "base_grand_total":"10","billing_address":{},"items":[]}))
    .await?;
    let id = order.id;
    let path = format!("/api/v1/admin/orders/ord_{id}");
    request(app.get(format!("{path}?expand=direct")), &token)
        .await
        .assert_ok()
        .assert_json_path("payment_attempt_ids", json!([format!("testpay_{id}")]));
    request(app.get(&path), &token)
        .await
        .assert_ok()
        .assert_json_path("payment_attempt_ids", json!([]));
    request(app.get(format!("{path}/transactions")), &token)
        .await
        .assert_ok()
        .assert_json_path("items", json!([]))
        .assert_json_path("paid.amount_minor", 0)
        .assert_json_path(
            "attempts",
            json!([{"id":format!("testpay_{id}"),"state":"rejected","created_at":"2026-12-31T10:00:00Z",
                "provider":"testpay","operator_transaction_id":"OP-1"}]),
        );
    Ok(())
}

#[laravel::test(app=enabled)]
async fn sale_holds_change_availability_without_changing_physical_stock(app: Application) -> laravel::Result<()> {
    use app::inventory::holds;
    let token = admin(&app, "inventory:read").await?;
    let p = set_product_stock(&create_simple_product(json!({})).await?, 7).await?;
    let path = format!("/api/v1/admin/inventory/availability/var_{}", p.id);
    let read = async || request(app.get(&path), &token).await.assert_ok().json().clone();
    let before = read().await;
    assert_eq!(before["salable"], 7);

    let reason = ["missing_sku".to_owned()];
    assert!(holds::set(p.id, "import", &reason).await?);
    let held = read().await;
    assert_eq!(held["salable"], 0);
    assert_eq!(held["backorders"], false);
    assert_eq!(held["on_hand"], 7);
    assert!(held["revision"].as_i64() > before["revision"].as_i64());
    assert!(!holds::set(p.id, "import", &reason).await?);
    assert_eq!(read().await["revision"], held["revision"]);

    holds::set(p.id, "other", &reason).await?;
    holds::set(p.id, "import", &[]).await?;
    let remaining = read().await;
    assert_eq!(remaining["salable"], 0);
    holds::set(p.id, "other", &[]).await?;
    let released = read().await;
    assert_eq!(released["salable"], 7);
    assert_eq!(released["on_hand"], 7);
    assert!(released["revision"].as_i64() > remaining["revision"].as_i64());
    Ok(())
}
