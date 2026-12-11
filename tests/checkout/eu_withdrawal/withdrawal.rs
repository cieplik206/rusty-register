//! Port of `packages/Webkul/EUWithdrawal/tests/Feature/WithdrawalTest.php`.
//!
//! The signed-in customer's requests go through a [`Shopper`]; `$found->channel` (a `morphTo`
//! the order model has no counterpart of) is the channel of the order's `channel_id`.

use app::eu_withdrawal::WithdrawalStatus;
use app::models::core::Channel;
use app::models::eu_withdrawal::Withdrawal;
use app::models::sales::Order;
use app::models::user::Admin;
use app::shop::mail::customer::{GuestWithdrawalLink, WithdrawalConfirmation};
use app::support::core;
use app::support::faker::safe_email;
use app::support::routes::{self, Param};
use app::support::translator::{self, trans_in};
use laravel::mail;
use laravel::model::{create, update};
use laravel::str;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde_json::{Value, json};

use crate::support::order::{OrderItemEntry, create_guest_order, create_order};
use crate::support::shop::Shopper;
use crate::support::{admin_session, fake, form_fields, route, route_with, set_config};

/// `enableEuWithdrawal()`: turn the EU withdrawal feature on for the current channel.
async fn enable_eu_withdrawal() -> laravel::Result<()> {
    set_config(&[("sales.eu_withdrawal.general.enabled", json!("1"))]).await
}

/// `disableEuWithdrawal()`: turn the EU withdrawal feature off for the current channel.
async fn disable_eu_withdrawal() -> laravel::Result<()> {
    set_config(&[("sales.eu_withdrawal.general.enabled", json!("0"))]).await
}

/// `createWithdrawalRecord($order, $locale)`: record a received withdrawal for a customer order,
/// declared in the locale.
async fn create_withdrawal_record(order: &Order, locale: &str) -> laravel::Result<Withdrawal> {
    create!(Withdrawal {
        uuid: str::uuid().to_string(),
        order_id: order.id,
        customer_id: order.customer_id,
        is_guest: false,
        customer_email: order.customer_email.clone().unwrap_or_default(),
        channel_id: order.channel_id.unwrap_or_default(),
        locale: locale,
        received_at: laravel::now().timestamp(),
        status: WithdrawalStatus::RECEIVED,
    })
    .await
}

/// `$this->createOrder()`: an order of a new customer with one item.
async fn an_order() -> laravel::Result<Order> {
    create_order(json!({}), vec![OrderItemEntry::default()], None).await
}

/// `Withdrawal::query()->where('order_id', $orderId)->first()`.
async fn withdrawal_of(order: &Order) -> laravel::Result<Option<Withdrawal>> {
    Withdrawal::query()
        .filter(Withdrawal::order_id.eq(order.id))
        .first()
        .await
}

/// `$this->createGuestOrder(['customer_email' => fake()->unique()->safeEmail()])`.
async fn a_guest_order_with_a_unique_email() -> laravel::Result<Order> {
    create_guest_order(
        json!({ "customer_email": fake(safe_email) }),
        vec![OrderItemEntry::default()],
    )
    .await
}

// Observer (Append-Only)

#[laravel::test]
async fn should_reject_the_deletion_of_a_withdrawal_record(_app: Application) -> laravel::Result<()> {
    let withdrawal = create_withdrawal_record(&an_order().await?, "en").await?;

    assert!(withdrawal.delete().await.is_err());

    Ok(())
}

#[laravel::test]
async fn should_reject_a_change_to_an_evidence_column_after_insert(_app: Application) -> laravel::Result<()> {
    let mut withdrawal = create_withdrawal_record(&an_order().await?, "en").await?;

    assert!(
        update!(withdrawal {
            customer_email: "changed@example.test",
        })
        .await
        .is_err()
    );

    Ok(())
}

#[laravel::test]
async fn should_allow_a_change_to_an_operational_column(_app: Application) -> laravel::Result<()> {
    let mut withdrawal = create_withdrawal_record(&an_order().await?, "en").await?;

    update!(withdrawal {
        status: WithdrawalStatus::REFUNDED,
        refunded_at: Some(laravel::now().timestamp()),
        refund_note: Some("Refund #123"),
    })
    .await?;

    assert_eq!(
        Withdrawal::query().find_or_fail(withdrawal.id).await?.status,
        WithdrawalStatus::REFUNDED
    );

    Ok(())
}

// Auth Flow

#[laravel::test]
async fn should_answer_not_found_on_the_create_route_when_the_channel_toggle_is_off(
    app: Application,
) -> laravel::Result<()> {
    disable_eu_withdrawal().await?;

    let shopper = Shopper::new(&app);

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::default()],
        Some(shopper.login_as_customer(None).await?),
    )
    .await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.eu_withdrawal.create",
            vec![order.id.into()],
        )))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn should_create_a_withdrawal_record_and_send_the_confirmation_email_for_a_signed_in_customer(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();

    enable_eu_withdrawal().await?;

    let shopper = Shopper::new(&app);

    let customer = shopper.login_as_customer(None).await?;

    let order = create_order(json!({}), vec![OrderItemEntry::default()], Some(customer.clone())).await?;

    let response = shopper
        .send(
            shopper
                .post(route_with(
                    "shop.customers.account.eu_withdrawal.store",
                    vec![order.id.into()],
                ))
                .form(form_fields(json!({ "reason_text": "Changed my mind." }))),
        )
        .await;

    let withdrawal = withdrawal_of(&order).await?;

    let withdrawal = withdrawal.expect("a withdrawal was recorded");
    assert_eq!(withdrawal.status, WithdrawalStatus::RECEIVED);
    assert_eq!(Some(withdrawal.customer_email.clone()), customer.email);
    assert_eq!(withdrawal.reason_text.as_deref(), Some("Changed my mind."));

    response.assert_redirect_to(route_with(
        "shop.customers.account.eu_withdrawal.show",
        vec![withdrawal.uuid.clone().into()],
    ));

    mail.assert_sent::<WithdrawalConfirmation>();

    Ok(())
}

#[laravel::test]
async fn should_accept_a_withdrawal_without_a_reason_since_a_reason_is_legally_optional(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();

    enable_eu_withdrawal().await?;

    let shopper = Shopper::new(&app);

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::default()],
        Some(shopper.login_as_customer(None).await?),
    )
    .await?;

    shopper
        .send(
            shopper
                .post(route_with(
                    "shop.customers.account.eu_withdrawal.store",
                    vec![order.id.into()],
                ))
                .form(form_fields(json!({}))),
        )
        .await
        .assert_redirect();

    assert_eq!(
        withdrawal_of(&order)
            .await?
            .expect("a withdrawal was recorded")
            .reason_text,
        None
    );

    Ok(())
}

#[laravel::test]
async fn should_keep_the_first_withdrawal_record_when_the_declaration_is_submitted_twice(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();

    enable_eu_withdrawal().await?;

    let shopper = Shopper::new(&app);

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::default()],
        Some(shopper.login_as_customer(None).await?),
    )
    .await?;

    let store = route_with("shop.customers.account.eu_withdrawal.store", vec![order.id.into()]);

    shopper
        .send(
            shopper
                .post(&store)
                .form(form_fields(json!({ "reason_text": "first" }))),
        )
        .await;
    shopper
        .send(
            shopper
                .post(&store)
                .form(form_fields(json!({ "reason_text": "second" }))),
        )
        .await;

    assert_eq!(
        Withdrawal::query()
            .filter(Withdrawal::order_id.eq(order.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        withdrawal_of(&order)
            .await?
            .expect("a withdrawal was recorded")
            .reason_text
            .as_deref(),
        Some("first")
    );

    Ok(())
}

// Guest Flow

#[laravel::test]
async fn should_email_a_magic_link_when_a_guest_lookup_matches_an_order(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    enable_eu_withdrawal().await?;

    let order = a_guest_order_with_a_unique_email().await?;

    let found = Order::query()
        .filter(Order::increment_id.eq(order.increment_id.clone()))
        .filter(Order::customer_email.eq(order.customer_email.clone()))
        .filter(Order::is_guest.eq(true))
        .first()
        .await?;

    let found = found.expect("order should match before HTTP lookup is exercised");
    let channel = match found.channel_id {
        Some(channel_id) => Channel::query().find(channel_id).await?,
        None => None,
    };
    let channel = channel.expect("order must morphTo a channel");
    assert!(
        core::config::is_truthy(&core::load().await?.config_data_in(
            "sales.eu_withdrawal.general.enabled",
            Some(&channel.code),
            None,
        )),
        "config flag must be enabled for the order channel"
    );

    let shopper = Shopper::new(&app);

    shopper
        .send(
            shopper
                .post(route("shop.eu_withdrawal.guest.lookup.submit"))
                .form(form_fields(json!({
                    "order_increment_id": order.increment_id,
                    "email": order.customer_email,
                }))),
        )
        .await
        .assert_redirect()
        .assert_session_has("lookup_sent", true);

    mail.assert_queued_where::<GuestWithdrawalLink>(|queued| {
        Some(queued.mailable().to_email.as_str()) == order.customer_email.as_deref()
    });

    Ok(())
}

#[laravel::test]
async fn should_not_reveal_whether_a_guest_order_exists_when_a_lookup_misses(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    enable_eu_withdrawal().await?;

    let shopper = Shopper::new(&app);

    shopper
        .send(
            shopper
                .post(route("shop.eu_withdrawal.guest.lookup.submit"))
                .form(form_fields(json!({
                    "order_increment_id": "NON-EXISTENT",
                    "email": "no-such@example.test",
                }))),
        )
        .await
        .assert_redirect()
        .assert_session_has("lookup_sent", true);

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn should_complete_a_guest_withdrawal_through_a_signed_url(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    enable_eu_withdrawal().await?;

    let order = a_guest_order_with_a_unique_email().await?;

    let signed_store_url = routes::temporary_signed_url(
        "shop.eu_withdrawal.guest.store",
        laravel::now().plus(24.hours()).timestamp(),
        vec![Param::Named("orderId".into(), order.id.to_string())],
    )?;

    let shopper = Shopper::new(&app);

    shopper
        .send(
            shopper
                .post(signed_store_url)
                .form(form_fields(json!({ "reason_text": "No longer needed." }))),
        )
        .await
        .assert_redirect();

    let withdrawal = withdrawal_of(&order).await?;

    let withdrawal = withdrawal.expect("a withdrawal was recorded");
    assert!(withdrawal.is_guest);
    assert_eq!(withdrawal.customer_id, None);
    assert_eq!(Some(withdrawal.customer_email), order.customer_email);

    mail.assert_sent::<WithdrawalConfirmation>();

    Ok(())
}

#[laravel::test]
async fn should_reject_the_guest_store_endpoint_without_a_valid_signature(app: Application) -> laravel::Result<()> {
    enable_eu_withdrawal().await?;

    let order = create_guest_order(json!({}), vec![OrderItemEntry::default()]).await?;

    let shopper = Shopper::new(&app);

    shopper
        .send(
            shopper
                .post(route_with("shop.eu_withdrawal.guest.store", vec![order.id.into()]))
                .form(form_fields(json!({}))),
        )
        .await
        .assert_forbidden();

    Ok(())
}

// Admin

#[laravel::test]
async fn should_tell_the_admin_the_confirmation_was_resent_in_the_admin_s_own_language(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();

    let withdrawal = create_withdrawal_record(&an_order().await?, "ar").await?;

    translator::set_locale("en");

    let admin = Admin::factory().create().await?;

    let response = app
        .post(route_with(
            "admin.sales.eu_withdrawals.resend_confirmation",
            vec![withdrawal.id.into()],
        ))
        .with_session(admin_session(&admin))
        .await;

    let resent_in_ar = trans_in("admin::app.eu-withdrawal.flash.confirmation-resent", &[], "ar");

    assert_eq!(translator::locale(), "en");
    response.assert_session_has(
        "success",
        trans_in("admin::app.eu-withdrawal.flash.confirmation-resent", &[], "en"),
    );
    response.assert_session_where("success", |success: Value| success != json!(resent_in_ar));

    mail.assert_sent::<WithdrawalConfirmation>();

    Ok(())
}
