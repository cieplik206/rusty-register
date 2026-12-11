//! Port of `packages/Webkul/Admin/tests/Feature/Customers/CustomerAddressTest.php`.

use app::models::customer::{Customer, CustomerAddress};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use super::assert_only_json_validation_errors;
use crate::support::{admin_session, form_fields, login_as_admin, route_with};

// Reaching The Addresses

#[laravel::test]
async fn should_send_the_addresses_url_to_the_customer_the_addresses_belong_to(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let customer = Customer::factory().create().await?;

    app.get(route_with(
        "admin.customers.customers.addresses.index",
        vec![customer.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_redirect_to(route_with("admin.customers.customers.view", vec![customer.id.into()]));
    Ok(())
}

#[laravel::test]
async fn should_answer_not_found_for_the_addresses_of_a_customer_that_does_not_exist(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.customers.customers.addresses.index",
        vec![999999.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_not_found();
    Ok(())
}

// Managing Them From The Customer Screen

#[laravel::test]
async fn should_still_record_an_address_through_the_modal(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let customer = Customer::factory().create().await?;

    app.post(route_with(
        "admin.customers.customers.addresses.store",
        vec![customer.id.into()],
    ))
    .with_session(admin_session(&admin))
    .form(form_fields(json!({
        "customer_id": customer.id,
        "company_name": "Webkul",
        "first_name": "Demo",
        "last_name": "Customer",
        "email": customer.email,
        "address": ["1 Test Street"],
        "country": "IN",
        "state": "UP",
        "city": "Noida",
        "postcode": "201301",
        "phone": "1234567890",
    })))
    .await
    .assert_ok();

    assert_eq!(
        CustomerAddress::query()
            .filter(CustomerAddress::customer_id.eq(customer.id))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn should_still_make_an_address_the_default_through_the_modal(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let customer = Customer::factory().create().await?;

    let mut address = create!(CustomerAddress::factory() {
        customer_id: customer.id,
    })
    .await?;

    app.post(route_with(
        "admin.customers.customers.addresses.set_default",
        vec![customer.id.into()],
    ))
    .with_session(admin_session(&admin))
    .form(form_fields(json!({ "set_as_default": address.id })))
    .await
    .assert_ok();

    address.refresh().await?;
    assert!(address.default_address);
    Ok(())
}

#[laravel::test]
async fn should_answer_not_found_when_the_address_to_default_does_not_belong_to_the_customer(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let customer = Customer::factory().create().await?;

    let mut other = create!(CustomerAddress::factory() {
        default_address: false,
    })
    .await?;

    app.post(route_with(
        "admin.customers.customers.addresses.set_default",
        vec![customer.id.into()],
    ))
    .with_session(admin_session(&admin))
    .form(form_fields(json!({ "set_as_default": other.id })))
    .await
    .assert_not_found();

    other.refresh().await?;
    assert!(!other.default_address);
    Ok(())
}

#[laravel::test]
async fn should_still_remove_an_address_through_the_modal(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let customer = Customer::factory().create().await?;

    let address = create!(CustomerAddress::factory() {
        customer_id: customer.id,
    })
    .await?;

    app.post(route_with(
        "admin.customers.customers.addresses.delete",
        vec![address.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok();

    assert!(CustomerAddress::find(address.id).await?.is_none());
    Ok(())
}

// The Owning Customer Comes From The Record, Not The Request

#[laravel::test]
async fn should_keep_an_address_with_its_own_customer_when_the_request_names_another(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let customer = Customer::factory().create().await?;

    let other = Customer::factory().create().await?;

    let mut address = create!(CustomerAddress::factory() {
        customer_id: customer.id,
    })
    .await?;

    app.put(route_with(
        "admin.customers.customers.addresses.update",
        vec![address.id.into()],
    ))
    .with_session(admin_session(&admin))
    .form(form_fields(json!({
        "customer_id": other.id,
        "first_name": "Demo",
        "last_name": "Customer",
        "email": customer.email,
        "address": ["1 Test Street"],
        "country": "IN",
        "state": "UP",
        "city": "Noida",
        "postcode": "201301",
        "phone": "1234567890",
    })))
    .await
    .assert_ok();

    address.refresh().await?;
    assert_eq!(address.customer_id, Some(customer.id));
    Ok(())
}

#[laravel::test]
async fn should_leave_another_customer_default_address_alone_when_updating_one_of_its_own(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let customer = Customer::factory().create().await?;

    let other = Customer::factory().create().await?;

    let mut default = create!(CustomerAddress::factory() {
        customer_id: other.id,
        default_address: true,
    })
    .await?;

    let mut address = create!(CustomerAddress::factory() {
        customer_id: customer.id,
        default_address: false,
    })
    .await?;

    app.put(route_with(
        "admin.customers.customers.addresses.update",
        vec![address.id.into()],
    ))
    .with_session(admin_session(&admin))
    .form(form_fields(json!({
        "customer_id": other.id,
        "default_address": 1,
        "first_name": "Demo",
        "last_name": "Customer",
        "email": customer.email,
        "address": ["1 Test Street"],
        "country": "IN",
        "state": "UP",
        "city": "Noida",
        "postcode": "201301",
        "phone": "1234567890",
    })))
    .await
    .assert_ok();

    default.refresh().await?;
    address.refresh().await?;
    assert!(default.default_address);
    assert!(address.default_address);
    Ok(())
}

#[laravel::test]
async fn should_leave_another_customer_default_address_alone_when_recording_one_through_the_modal(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let customer = Customer::factory().create().await?;

    let other = Customer::factory().create().await?;

    let mut default = create!(CustomerAddress::factory() {
        customer_id: other.id,
        default_address: true,
    })
    .await?;

    app.post(route_with(
        "admin.customers.customers.addresses.store",
        vec![customer.id.into()],
    ))
    .with_session(admin_session(&admin))
    .form(form_fields(json!({
        "customer_id": other.id,
        "default_address": 1,
        "first_name": "Demo",
        "last_name": "Customer",
        "email": customer.email,
        "address": ["1 Test Street"],
        "country": "IN",
        "state": "UP",
        "city": "Noida",
        "postcode": "201301",
        "phone": "1234567890",
    })))
    .await
    .assert_ok();

    default.refresh().await?;
    assert!(default.default_address);
    assert_eq!(
        CustomerAddress::query()
            .filter(CustomerAddress::customer_id.eq(customer.id))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn should_answer_not_found_when_recording_an_address_for_a_customer_that_does_not_exist(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route_with(
        "admin.customers.customers.addresses.store",
        vec![999999.into()],
    ))
    .with_session(admin_session(&admin))
    .form(form_fields(json!({
        "first_name": "Demo",
        "last_name": "Customer",
        "email": "demo@example.com",
        "address": ["1 Test Street"],
        "country": "IN",
        "state": "UP",
        "city": "Noida",
        "postcode": "201301",
        "phone": "1234567890",
    })))
    .await
    .assert_not_found();
    Ok(())
}

// Validation

#[laravel::test]
async fn should_refuse_street_lines_that_together_run_past_the_address_column(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let customer = Customer::factory().create().await?;

    let response = app
        .post(route_with(
            "admin.customers.customers.addresses.store",
            vec![customer.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({
            "first_name": "Demo",
            "last_name": "Customer",
            "email": customer.email,
            "address": ["a".repeat(200), "b".repeat(60)],
            "country": "IN",
            "state": "UP",
            "city": "Noida",
            "postcode": "201301",
            "phone": "1234567890",
        }))
        .await;

    response.assert_unprocessable();
    assert_only_json_validation_errors(&response, &["address"]);

    assert_eq!(
        CustomerAddress::query()
            .filter(CustomerAddress::customer_id.eq(customer.id))
            .count()
            .await?,
        0
    );
    Ok(())
}
