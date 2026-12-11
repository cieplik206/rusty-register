//! Port of `packages/Webkul/Shop/tests/Feature/Customers/AccountTest.php`.

use app::models::core::Channel;
use app::models::customer::{Customer, CustomerAddress};
use app::models::product::ProductReview;
use app::shop::mail::{ResetPasswordNotification, UpdatePasswordNotification};
use app::support::faker::e164_phone_number;
use app::support::translator::trans;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::checkout::assert_only_json_validation_errors;
use crate::support::order::{OrderItemEntry, create_order};
use crate::support::product::create_simple_product;
use crate::support::shop::Shopper;
use crate::support::{assert_see_text, fake, route, route_with};

const PNG: &[u8] = include_bytes!("../fixtures/image.png");

/// `addressOf($customer, $attributes)`: a saved address for the given customer, not the default
/// unless `default_address` says so.
async fn address_of(customer: &Customer, default_address: bool) -> laravel::Result<CustomerAddress> {
    create!(CustomerAddress::factory() {
        customer_id: Some(customer.id),
        default_address: default_address,
    })
    .await
}

/// `Customer::factory()->create(['password' => Hash::make($password)])`.
async fn customer_with_password(password: &str) -> laravel::Result<Customer> {
    create!(Customer::factory() {
        password: Some(laravel::hash::make(password).await?.into_string()),
    })
    .await
}

/// `fake()->firstName()`, `fake()->lastName()` and `fake()->e164PhoneNumber()`.
fn fake_first_name() -> String {
    fake(|fake| fake.first_name())
}

fn fake_last_name() -> String {
    fake(|fake| fake.last_name())
}

fn fake_phone() -> String {
    fake(e164_phone_number)
}

// Profile

#[laravel::test]
async fn should_return_the_profile_page(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = shopper.login_as_customer(None).await?;

    let response = shopper
        .send(shopper.get(route("shop.customers.account.profile.index")))
        .await;
    response.assert_ok();

    assert_see_text(&response, &customer.first_name);
    assert_see_text(&response, customer.email.as_deref().unwrap_or_default());
    Ok(())
}

#[laravel::test]
async fn should_return_the_profile_edit_page(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = shopper.login_as_customer(None).await?;

    let response = shopper
        .send(shopper.get(route("shop.customers.account.profile.edit")))
        .await;
    response.assert_ok();

    assert_see_text(&response, customer.email.as_deref().unwrap_or_default());
    Ok(())
}

#[laravel::test]
async fn should_update_the_customer_profile(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = shopper.login_as_customer(None).await?;

    let first_name = fake_first_name();
    let last_name = fake_last_name();

    shopper
        .post_json(
            route("shop.customers.account.profile.update"),
            json!({
                "first_name": first_name,
                "last_name": last_name,
                "gender": "Male",
                "email": customer.email,
                "phone": fake_phone(),
                "date_of_birth": laravel::now().date().checked_sub(20.years())?.to_string(),
            }),
        )
        .await
        .assert_redirect_to(route("shop.customers.account.profile.index"));

    app.assert_database_has(
        "customers",
        json!({ "id": customer.id, "first_name": first_name, "last_name": last_name }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_update_the_customer_password_and_send_email(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let mail = laravel::mail::fake();

    let current_password = fake(|fake| fake.alphanumeric(10));

    let mut customer = customer_with_password(&current_password).await?;

    shopper.login_as_customer(Some(customer.clone())).await?;

    let new_password = fake(|fake| fake.alphanumeric(10));

    shopper
        .post_json(
            route("shop.customers.account.profile.update"),
            json!({
                "first_name": customer.first_name,
                "last_name": customer.last_name,
                "gender": "Male",
                "email": customer.email,
                "phone": fake_phone(),
                "current_password": current_password,
                "new_password": new_password,
                "new_password_confirmation": new_password,
            }),
        )
        .await
        .assert_redirect_to(route("shop.customers.account.profile.index"));

    customer.refresh().await?;

    assert!(laravel::hash::check(&new_password, customer.password.clone().unwrap_or_default()).await);

    let email = customer.email.clone().unwrap_or_default();

    mail.assert_queued_where::<UpdatePasswordNotification>(|queued| queued.has_to(&email));
    Ok(())
}

#[laravel::test]
async fn should_update_the_customer_profile_when_the_image_control_sends_nothing_picked(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = shopper.login_as_customer(None).await?;

    let first_name = fake_first_name();

    shopper
        .post_json(
            route("shop.customers.account.profile.update"),
            json!({
                "first_name": first_name,
                "last_name": customer.last_name,
                "gender": "Male",
                "email": customer.email,
                "phone": fake_phone(),
                "image": [""],
            }),
        )
        .await
        .assert_redirect_to(route("shop.customers.account.profile.index"));

    app.assert_database_has("customers", json!({ "id": customer.id, "first_name": first_name }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_profile_update(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper.login_as_customer(None).await?;

    shopper
        .post_json(
            route("shop.customers.account.profile.update"),
            json!({
                "gender": "UNKNOWN",
                "date_of_birth": laravel::now().date().tomorrow()?.to_string(),
                "email": "WRONG_EMAIL",
                "image": "INVALID",
            }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["first_name"])
        .assert_invalid(&["last_name"])
        .assert_invalid(&["gender"])
        .assert_invalid(&["email"]);
    Ok(())
}

#[laravel::test]
async fn should_name_the_profile_image_by_its_label_when_it_is_not_an_image(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper.login_as_customer(None).await?;

    // `UploadedFile::fake()->image('avatar.php')`: image bytes under a `.php` name.
    shopper
        .send(
            shopper
                .post(route("shop.customers.account.profile.update"))
                .header("accept", "application/json")
                .attach("image[0]", Attachment::from_data(PNG.to_vec(), "avatar.php")),
        )
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("image.0", "The Profile Image field")]);
    Ok(())
}

#[laravel::test]
async fn should_update_the_profile_when_the_same_email_exists_on_another_channel(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let channel = Channel::factory().create().await?;

    let mut customer = Customer::factory().create().await?;

    create!(Customer::factory() {
        email: customer.email.clone(),
        channel_id: channel.id,
    })
    .await?;

    shopper.login_as_customer(Some(customer.clone())).await?;

    let first_name = fake_first_name();

    shopper
        .post_json(
            route("shop.customers.account.profile.update"),
            json!({
                "first_name": first_name,
                "last_name": fake_last_name(),
                "gender": "Other",
                "email": customer.email,
                "phone": fake_phone(),
            }),
        )
        .await
        .assert_redirect_to(route("shop.customers.account.profile.index"));

    customer.refresh().await?;

    assert_eq!(customer.first_name, first_name);
    Ok(())
}

#[laravel::test]
async fn should_still_refuse_an_email_another_customer_holds_on_the_same_channel(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let rival = create!(Customer::factory() { channel_id: customer.channel_id }).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .post_json(
            route("shop.customers.account.profile.update"),
            json!({
                "first_name": fake_first_name(),
                "last_name": fake_last_name(),
                "gender": "Other",
                "email": rival.email,
                "phone": fake_phone(),
            }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);
    Ok(())
}

// Delete Account

#[laravel::test]
async fn should_delete_the_customer_account(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = customer_with_password("admin123").await?;

    let customer_id = customer.id;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .post_json(
            route("shop.customers.account.profile.destroy"),
            json!({ "password": "admin123" }),
        )
        .await
        .assert_redirect_to(route("shop.customer.session.index"))
        .assert_session_has(
            "success",
            trans("shop::app.customers.account.profile.index.delete-success", &[]),
        );

    app.assert_database_missing("customers", json!({ "id": customer_id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_delete_the_account_while_an_order_is_still_open(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = customer_with_password("admin123").await?;

    create_order(json!({}), vec![OrderItemEntry::default()], Some(customer.clone())).await?;

    let customer_id = customer.id;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .post_json(
            route("shop.customers.account.profile.destroy"),
            json!({ "password": "admin123" }),
        )
        .await
        .assert_redirect_to(route("shop.customers.account.profile.index"))
        .assert_session_has(
            "error",
            trans("shop::app.customers.account.profile.index.order-pending", &[]),
        );

    app.assert_database_has("customers", json!({ "id": customer_id })).await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_delete_the_account_with_a_wrong_password(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = customer_with_password("admin123").await?;

    let customer_id = customer.id;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .post_json(
            route("shop.customers.account.profile.destroy"),
            json!({ "password": "not-my-password" }),
        )
        .await
        .assert_redirect()
        .assert_session_has(
            "error",
            trans("shop::app.customers.account.profile.index.wrong-password", &[]),
        );

    app.assert_database_has("customers", json!({ "id": customer_id })).await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_password_is_missing_on_account_delete(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper.login_as_customer(None).await?;

    shopper
        .post_json(route("shop.customers.account.profile.destroy"), json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["password"]);
    Ok(())
}

// Reviews

#[laravel::test]
async fn should_return_the_customer_reviews_page(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = Customer::factory().create().await?;

    let review = create!(ProductReview::factory() {
        product_id: product.id,
        customer_id: Some(customer.id as i32),
    })
    .await?;

    shopper.login_as_customer(Some(customer)).await?;

    let response = shopper
        .send(shopper.get(route("shop.customers.account.reviews.index")))
        .await;
    response.assert_ok();

    assert_see_text(&response, &review.title);
    Ok(())
}

// Addresses

#[laravel::test]
async fn should_return_the_addresses_page(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let address = address_of(&customer, false).await?;

    shopper.login_as_customer(Some(customer)).await?;

    let response = shopper
        .send(shopper.get(route("shop.customers.account.addresses.index")))
        .await;
    response.assert_ok();

    assert_see_text(
        &response,
        &trans("shop::app.customers.account.addresses.index.add-address", &[]),
    );
    assert_see_text(&response, &address.first_name);
    Ok(())
}

#[laravel::test]
async fn should_return_the_address_create_page(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper.login_as_customer(None).await?;

    let response = shopper
        .send(shopper.get(route("shop.customers.account.addresses.create")))
        .await;
    response.assert_ok();

    assert_see_text(
        &response,
        &trans("shop::app.customers.account.addresses.index.add-address", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_store_a_customer_address(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = shopper.login_as_customer(None).await?;

    let address = shopper.storefront_address(json!({ "company_name": fake(|fake| fake.company()) }));

    shopper
        .post_json(route("shop.customers.account.addresses.store"), address.clone())
        .await
        .assert_redirect_to(route("shop.customers.account.addresses.index"))
        .assert_session_has(
            "success",
            trans("shop::app.customers.account.addresses.index.create-success", &[]),
        );

    app.assert_database_has(
        "addresses",
        json!({
            "customer_id": customer.id,
            "address_type": CustomerAddress::ADDRESS_TYPE,
            "first_name": address["first_name"],
            "last_name": address["last_name"],
            "company_name": address["company_name"],
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_address_store(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper.login_as_customer(None).await?;

    shopper
        .post_json(route("shop.customers.account.addresses.store"), json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["first_name"])
        .assert_invalid(&["last_name"])
        .assert_invalid(&["email"])
        .assert_invalid(&["address"])
        .assert_invalid(&["city"])
        .assert_invalid(&["phone"])
        .assert_invalid(&["country"]);
    Ok(())
}

#[laravel::test]
async fn should_refuse_street_lines_that_together_run_past_the_address_column_on_address_store(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = shopper.login_as_customer(None).await?;

    let response = shopper
        .post_json(
            route("shop.customers.account.addresses.store"),
            shopper.storefront_address(json!({ "address": ["a".repeat(200), "b".repeat(60)] })),
        )
        .await;
    response.assert_unprocessable();

    assert_only_json_validation_errors(&response, &["address"]);

    app.assert_database_missing("addresses", json!({ "customer_id": customer.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_return_the_address_edit_page(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let address = address_of(&customer, false).await?;

    shopper.login_as_customer(Some(customer)).await?;

    let response = shopper
        .send(shopper.get(route_with(
            "shop.customers.account.addresses.edit",
            vec![address.id.into()],
        )))
        .await;
    response.assert_ok();

    assert_see_text(
        &response,
        &trans("shop::app.customers.account.addresses.edit.title", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_not_show_the_address_edit_page_of_another_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let address = address_of(&Customer::factory().create().await?, false).await?;

    shopper.login_as_customer(None).await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.addresses.edit",
            vec![address.id.into()],
        )))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn should_update_a_customer_address(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let address = address_of(&customer, false).await?;

    shopper.login_as_customer(Some(customer)).await?;

    let payload = shopper.storefront_address(json!({ "company_name": fake(|fake| fake.company()) }));

    shopper
        .put_json(
            route_with("shop.customers.account.addresses.update", vec![address.id.into()]),
            payload.clone(),
        )
        .await
        .assert_redirect_to(route("shop.customers.account.addresses.index"))
        .assert_session_has(
            "success",
            trans("shop::app.customers.account.addresses.index.edit-success", &[]),
        );

    app.assert_database_has(
        "addresses",
        json!({
            "id": address.id,
            "first_name": payload["first_name"],
            "last_name": payload["last_name"],
            "company_name": payload["company_name"],
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_not_update_the_address_of_another_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let address = address_of(&Customer::factory().create().await?, false).await?;

    shopper.login_as_customer(None).await?;

    shopper
        .put_json(
            route_with("shop.customers.account.addresses.update", vec![address.id.into()]),
            shopper.storefront_address(json!({})),
        )
        .await
        .assert_redirect_to(route("shop.customers.account.addresses.index"))
        .assert_session_has(
            "warning",
            trans("shop::app.customers.account.addresses.index.security-warning", &[]),
        );

    app.assert_database_has(
        "addresses",
        json!({
            "id": address.id,
            "first_name": address.first_name,
            "customer_id": address.customer_id,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_address_update(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let address = address_of(&customer, false).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .put_json(
            route_with("shop.customers.account.addresses.update", vec![address.id.into()]),
            json!({}),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["first_name"])
        .assert_invalid(&["last_name"]);
    Ok(())
}

#[laravel::test]
async fn should_make_an_address_the_default_and_unset_the_previous_one(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let previous_default = address_of(&customer, true).await?;

    let address = address_of(&customer, false).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .send(
            shopper
                .patch(route_with(
                    "shop.customers.account.addresses.update.default",
                    vec![address.id.into()],
                ))
                .json(json!({})),
        )
        .await
        .assert_redirect();

    app.assert_database_has("addresses", json!({ "id": address.id, "default_address": true }))
        .await;

    app.assert_database_has(
        "addresses",
        json!({ "id": previous_default.id, "default_address": false }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_not_make_the_address_of_another_customer_the_default(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let address = address_of(&Customer::factory().create().await?, false).await?;

    shopper.login_as_customer(None).await?;

    shopper
        .send(
            shopper
                .patch(route_with(
                    "shop.customers.account.addresses.update.default",
                    vec![address.id.into()],
                ))
                .json(json!({})),
        )
        .await
        .assert_redirect();

    app.assert_database_has("addresses", json!({ "id": address.id, "default_address": false }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_delete_a_customer_address(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let address = address_of(&customer, false).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .delete_json(
            route_with("shop.customers.account.addresses.delete", vec![address.id.into()]),
            json!({}),
        )
        .await
        .assert_redirect_to(route("shop.customers.account.addresses.index"))
        .assert_session_has(
            "success",
            trans("shop::app.customers.account.addresses.index.delete-success", &[]),
        );

    app.assert_database_missing("addresses", json!({ "id": address.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_not_delete_the_address_of_another_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let address = address_of(&Customer::factory().create().await?, false).await?;

    shopper.login_as_customer(None).await?;

    shopper
        .delete_json(
            route_with("shop.customers.account.addresses.delete", vec![address.id.into()]),
            json!({}),
        )
        .await
        .assert_not_found();

    app.assert_database_has("addresses", json!({ "id": address.id })).await;
    Ok(())
}

#[laravel::test]
async fn should_not_let_the_address_api_update_the_address_of_another_customer(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let address = address_of(&Customer::factory().create().await?, false).await?;

    shopper.login_as_customer(None).await?;

    shopper
        .put_json(
            route_with("shop.api.customers.account.addresses.update", vec![address.id.into()]),
            shopper.storefront_address(json!({ "id": address.id })),
        )
        .await
        .assert_forbidden();

    app.assert_database_has(
        "addresses",
        json!({ "id": address.id, "first_name": address.first_name }),
    )
    .await;
    Ok(())
}

// Forgot Password

#[laravel::test]
async fn should_send_password_reset_email(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let notifications = laravel::notification::fake();

    let customer = Customer::factory().create().await?;

    shopper
        .post_json(
            route("shop.customers.forgot_password.store"),
            json!({ "email": customer.email }),
        )
        .await
        .assert_redirect_to(route("shop.customers.forgot_password.create"));

    app.assert_database_has("customer_password_resets", json!({ "email": customer.email }))
        .await;

    notifications.assert_sent_to::<ResetPasswordNotification>(&customer);
    Ok(())
}

#[laravel::test]
async fn should_not_send_reset_email_for_non_existent_email(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper
        .post_json(
            route("shop.customers.forgot_password.store"),
            json!({ "email": "nonexistent@example.com" }),
        )
        .await
        .assert_redirect_to(route("shop.customers.forgot_password.create"));

    app.assert_database_missing(
        "customer_password_resets",
        json!({ "email": "nonexistent@example.com" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_email_is_missing_on_forgot_password(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper
        .post_json(route("shop.customers.forgot_password.store"), json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);
    Ok(())
}
