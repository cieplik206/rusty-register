use app::shop::stock_alerts::{NotifyStockAlerts, StockAlertMessage};
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::{mail, queue};
use serde_json::json;

use crate::support::product::{create_product, create_simple_product, set_product_stock};
use crate::support::shop::Shopper;

#[laravel::test]
async fn stock_alerts_are_private_and_rearm_after_cancellation(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;
    let endpoint = format!("/api/products/{}/stock-alerts/{}", product.id, product.id);
    let buyer = Shopper::new(&app);
    let stranger = Shopper::new(&app);
    let email = json!({"email":" buyer@example.test "});
    set_product_stock(&product, 2).await?;
    buyer.post_json(&endpoint, email.clone()).await.assert_status(409);
    set_product_stock(&product, 0).await?;
    buyer
        .post_json(&endpoint, json!({"email":"bad"}))
        .await
        .assert_status(422);
    buyer
        .post_json(&endpoint, email.clone())
        .await
        .assert_ok()
        .assert_json_path("accepted", true);
    stranger
        .get_json(&endpoint)
        .await
        .assert_ok()
        .assert_json_path("subscribed", false);
    stranger
        .post_json(&endpoint, email.clone())
        .await
        .assert_ok()
        .assert_json_path("accepted", true);
    stranger
        .delete_json(&endpoint, json!({}))
        .await
        .assert_ok()
        .assert_json_path("subscribed", false);
    buyer
        .get_json(&endpoint)
        .await
        .assert_ok()
        .assert_json_path("subscribed", true);
    buyer
        .delete_json(&endpoint, json!({}))
        .await
        .assert_ok()
        .assert_json_path("subscribed", false);
    buyer
        .post_json(&endpoint, email)
        .await
        .assert_ok()
        .assert_json_path("accepted", true);
    let transport = mail::fake();
    app.job(NotifyStockAlerts { product_id: product.id })
        .await
        .assert_succeeded();
    transport.assert_nothing_sent();
    let jobs = queue::fake().only::<NotifyStockAlerts>();
    set_product_stock(&product, 2).await?;
    jobs.assert_pushed_where::<NotifyStockAlerts>(|job| job.product_id == product.id);
    for _ in 0..2 {
        app.job(NotifyStockAlerts { product_id: product.id })
            .await
            .assert_succeeded();
    }
    transport.assert_sent_where::<StockAlertMessage>(|m| {
        m.has_to("buyer@example.test") && m.text().is_some_and(|body| body.contains("locale=en"))
    });
    transport.assert_sent_times::<StockAlertMessage>(1);
    buyer
        .get_json(&endpoint)
        .await
        .assert_ok()
        .assert_json_path("subscribed", false);
    Ok(())
}

#[laravel::test]
async fn stock_alerts_belong_to_a_listed_size_of_one_card(app: Application) -> laravel::Result<()> {
    let card = create_product("configurable", json!({})).await?;
    let mut size = create_simple_product(json!({})).await?;
    update!(size {
        parent_id: Some(card.id)
    })
    .await?;
    set_product_stock(&size, 0).await?;
    let other = create_simple_product(json!({})).await?;
    let buyer = Shopper::new(&app);
    for invalid in [
        (size.id, size.id),
        (other.id, size.id),
        (card.id, other.id),
        (card.id, card.id),
    ] {
        buyer
            .post_json(
                format!("/api/products/{}/stock-alerts/{}", invalid.0, invalid.1),
                json!({"email":"buyer@example.test"}),
            )
            .await
            .assert_status(404);
    }
    let endpoint = format!("/api/products/{}/stock-alerts/{}", card.id, size.id);
    buyer
        .post_json(&endpoint, json!({"email":"buyer@example.test"}))
        .await
        .assert_ok();
    buyer
        .get_json(&endpoint)
        .await
        .assert_ok()
        .assert_json_path("subscribed", true);
    let transport = mail::fake();
    set_product_stock(&size, 1).await?;
    app.job(NotifyStockAlerts { product_id: size.id })
        .await
        .assert_succeeded();
    transport.assert_sent_where::<StockAlertMessage>(|m| {
        m.text()
            .is_some_and(|body| body.contains(&format!("selected_size={}", size.id)) && body.contains(&size.sku))
    });
    Ok(())
}

#[laravel::test]
async fn stock_alerts_for_an_accounts_verified_address_follow_the_account(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;
    set_product_stock(&product, 0).await?;
    let endpoint = format!("/api/products/{}/stock-alerts/{}", product.id, product.id);
    let guest = Shopper::new(&app);
    let owner = Shopper::new(&app);
    let customer = owner.login_as_customer(None).await?;
    let address = json!({"email": customer.email});
    guest.post_json(&endpoint, address.clone()).await.assert_ok();
    owner.post_json(&endpoint, address).await.assert_ok();
    guest
        .delete_json(&endpoint, json!({}))
        .await
        .assert_ok()
        .assert_json_path("subscribed", false);
    let next_session = Shopper::new(&app);
    next_session.login_as_customer(Some(customer)).await?;
    next_session
        .get_json(&endpoint)
        .await
        .assert_ok()
        .assert_json_path("subscribed", true);
    next_session.delete_json(&endpoint, json!({})).await.assert_ok();
    owner
        .get_json(&endpoint)
        .await
        .assert_ok()
        .assert_json_path("subscribed", false);
    Ok(())
}

#[laravel::test]
async fn stock_alerts_use_the_host_channel_and_recipient_locale(app: Application) -> laravel::Result<()> {
    use crate::support::product::default_channel;
    use app::models::core::{Channel, Locale};
    use app::support::core;
    use laravel::model::create;

    let channel = default_channel().await?;
    let other = create!(Channel::factory() { hostname: "https://other.example.test" }).await?;
    let polish = match Locale::query().filter(Locale::code.eq("pl")).first().await? {
        Some(locale) => locale,
        None => create!(Locale::factory() { code: "pl", name: "Polski" }).await?,
    };
    channel.locales().sync([channel.default_locale_id, polish.id]).await?;
    core::refresh().await?;
    let product = create_simple_product(json!({})).await?;
    set_product_stock(&product, 0).await?;
    let path = format!("/api/products/{}/stock-alerts/{}", product.id, product.id);
    let buyer = Shopper::new(&app);
    let address = json!({"email":"channel@example.test"});
    buyer
        .for_channel(&other)
        .post_json(&path, address.clone())
        .await
        .assert_status(404);
    buyer
        .for_channel(&channel)
        .post_json(&path, json!({"email":"channel@example.test","channel":other.code}))
        .await
        .assert_status(404);
    buyer.post_json(format!("{path}?locale=pl"), address).await.assert_ok();
    app.assert_database_has(
        "product_stock_alerts",
        json!({"product_id":product.id,"channel_id":channel.id,"locale":"pl"}),
    )
    .await;
    let transport = mail::fake();
    set_product_stock(&product, 2).await?;
    app.job(NotifyStockAlerts { product_id: product.id })
        .await
        .assert_succeeded();
    transport.assert_sent_where::<StockAlertMessage>(|m| {
        m.subject() == "Produkt znów dostępny" && m.text().is_some_and(|body| body.contains("locale=pl"))
    });
    transport.assert_sent_times::<StockAlertMessage>(1);
    Ok(())
}
