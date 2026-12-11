//! Port of `packages/Webkul/Admin/tests/Feature/Marketing/Promotions/CartRuleTest.php`.

use app::models::cart_rule::{CartRule, CartRuleCoupon};
use app::support::translator::trans;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_price, assert_see_text, fake, login_as_admin, route, route_with};

/// `createCartRule($attributes)`'s `afterCreating`: the rule offered on the default channel to the
/// three seeded customer groups. Pass it the rule the factory created with the test's attributes.
async fn with_channels_and_customer_groups(rule: CartRule) -> laravel::Result<CartRule> {
    rule.cart_rule_channels().sync([1u32]).await?;
    rule.cart_rule_customer_groups().sync([1u32, 2, 3]).await?;
    Ok(rule)
}

/// `createCartRule()`.
async fn create_cart_rule() -> laravel::Result<CartRule> {
    with_channels_and_customer_groups(CartRule::factory().create().await?).await
}

/// `createCartRule(['coupon_type' => 1, 'use_auto_generation' => true])`.
async fn create_auto_generated_coupon_rule() -> laravel::Result<CartRule> {
    with_channels_and_customer_groups(
        create!(CartRule::factory() {
            coupon_type: 1,
            use_auto_generation: true,
        })
        .await?,
    )
    .await
}

/// `copiedCartRuleOf($cartRule)`: the copy the controller made of a cart rule, found by the name
/// it gives a copy.
async fn copied_cart_rule_of(cart_rule: &CartRule) -> laravel::Result<CartRule> {
    let name = copy_name(cart_rule);

    CartRule::query()
        .filter(CartRule::name.eq(name))
        .order_by(CartRule::id.desc())
        .first_or_fail()
        .await
}

/// `trans('admin::app.marketing.promotions.cart-rules.index.datagrid.copy-of', ['value' => $cartRule->name])`.
fn copy_name(cart_rule: &CartRule) -> String {
    trans(
        "admin::app.marketing.promotions.cart-rules.index.datagrid.copy-of",
        &[("value", cart_rule.name.as_deref().unwrap_or_default())],
    )
}

/// `->pluck('id')->all()`, sorted for `toEqualCanonicalizing`.
fn sorted_ids(ids: impl Iterator<Item = u32>) -> Vec<u32> {
    let mut ids: Vec<u32> = ids.collect();
    ids.sort_unstable();
    ids
}

// Index

#[laravel::test]
async fn should_return_the_cart_rule_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.promotions.cart_rules.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.cart-rules.index.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.cart-rules.index.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_cart_rule_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.marketing.promotions.cart_rules.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_cart_rule_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.promotions.cart_rules.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.cart-rules.create.title", &[]),
    );
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_cart_rule(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let name = fake(|f| f.words(3));
    let description = fake(|f| f.sentence());
    let action_type = fake(|f| *f.pick(&["by_percent", "by_fixed", "cart_fixed", "buy_x_get_y"]));

    app.post(route("admin.marketing.promotions.cart_rules.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": name,
            "description": description,
            "channels": [1],
            "customer_groups": [1, 2, 3],
            "discount_amount": 15,
            "coupon_type": 0,
            "action_type": action_type,
            "starts_from": "",
            "ends_till": "",
        }))
        .await
        .assert_redirect_to(route("admin.marketing.promotions.cart_rules.index"));

    app.assert_database_has(
        "cart_rules",
        json!({ "name": name, "description": description, "action_type": action_type }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.promotions.cart_rules.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["channels"])
        .assert_invalid(&["customer_groups"])
        .assert_invalid(&["coupon_type"])
        .assert_invalid(&["action_type"])
        .assert_invalid(&["discount_amount"]);
    Ok(())
}

// Copy

#[laravel::test]
async fn should_copy_an_existing_cart_rule(app: Application) -> laravel::Result<()> {
    let cart_rule = create_cart_rule().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with(
            "admin.marketing.promotions.cart_rules.copy",
            vec![cart_rule.id.into()],
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.cart-rules.edit.title", &[]),
    );

    app.assert_database_has("cart_rules", json!({ "name": copy_name(&cart_rule), "status": false }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_copy_the_channels_and_customer_groups_of_a_cart_rule_along_with_it(
    app: Application,
) -> laravel::Result<()> {
    let mut cart_rule = create_cart_rule().await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.marketing.promotions.cart_rules.copy",
        vec![cart_rule.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok();

    let mut copy = copied_cart_rule_of(&cart_rule).await?;

    cart_rule.load(CartRule::cart_rule_channels).await?;
    cart_rule.load(CartRule::cart_rule_customer_groups).await?;
    copy.load(CartRule::cart_rule_channels).await?;
    copy.load(CartRule::cart_rule_customer_groups).await?;

    assert_ne!(copy.id, cart_rule.id);
    assert_eq!(
        sorted_ids(copy.cart_rule_channels.iter().map(|channel| channel.id)),
        sorted_ids(cart_rule.cart_rule_channels.iter().map(|channel| channel.id))
    );
    assert_eq!(
        sorted_ids(copy.cart_rule_customer_groups.iter().map(|group| group.id)),
        sorted_ids(cart_rule.cart_rule_customer_groups.iter().map(|group| group.id))
    );
    Ok(())
}

#[laravel::test]
async fn should_copy_the_coupon_and_discount_settings_of_a_cart_rule_and_leave_the_copy_inactive(
    app: Application,
) -> laravel::Result<()> {
    let cart_rule = with_channels_and_customer_groups(
        create!(CartRule::factory() {
            status: true,
            coupon_type: 1,
            use_auto_generation: true,
            uses_per_coupon: 5,
            usage_per_customer: 2,
            action_type: Some("by_fixed".to_owned()),
            discount_amount: "12.5".parse::<Decimal>().expect("12.5 is a decimal"),
            condition_type: 1i8,
            conditions: Some(json!([
                {
                    "attribute": "cart|base_sub_total",
                    "attribute_type": "price",
                    "operator": ">=",
                    "value": "100",
                },
            ])),
        })
        .await?,
    )
    .await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.marketing.promotions.cart_rules.copy",
        vec![cart_rule.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok();

    let copy = copied_cart_rule_of(&cart_rule).await?;

    assert!(!copy.status);
    assert_eq!(copy.coupon_type, 1);
    assert!(copy.use_auto_generation);
    assert_eq!(copy.uses_per_coupon, 5);
    assert_eq!(copy.usage_per_customer, 2);
    assert_eq!(copy.action_type.as_deref(), Some("by_fixed"));
    assert_eq!(copy.condition_type, 1);
    assert_eq!(copy.conditions, cart_rule.conditions);
    assert_price(12.5, copy.discount_amount.to_f64().unwrap_or_default(), None);

    let fresh = CartRule::find_or_fail(cart_rule.id).await?;
    assert!(fresh.status);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_cart_rule_edit_page(app: Application) -> laravel::Result<()> {
    let cart_rule = create_cart_rule().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with(
            "admin.marketing.promotions.cart_rules.edit",
            vec![cart_rule.id.into()],
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.cart-rules.edit.title", &[]),
    );
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_cart_rule(app: Application) -> laravel::Result<()> {
    let cart_rule = create_cart_rule().await?;

    let admin = login_as_admin().await?;

    let name = fake(|f| f.words(3));

    app.put(route_with(
        "admin.marketing.promotions.cart_rules.update",
        vec![cart_rule.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": name,
        "description": fake(|f| f.sentence()),
        "channels": [1],
        "customer_groups": [1, 2, 3],
        "discount_amount": 20,
        "coupon_type": 0,
        "action_type": "by_fixed",
        "starts_from": "",
        "ends_till": "",
    }))
    .await
    .assert_redirect_to(route("admin.marketing.promotions.cart_rules.index"));

    app.assert_database_has(
        "cart_rules",
        json!({ "id": cart_rule.id, "name": name, "action_type": "by_fixed" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_persist_boolean_fields_when_storing_a_cart_rule(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.promotions.cart_rules.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": fake(|f| f.words(3)),
            "channels": [1],
            "customer_groups": [1, 2, 3],
            "discount_amount": 10,
            "coupon_type": 0,
            "action_type": "by_percent",
            "status": 1,
            "apply_to_shipping": 1,
            "free_shipping": 1,
            "end_other_rules": 1,
            "starts_from": "",
            "ends_till": "",
        }))
        .await
        .assert_redirect_to(route("admin.marketing.promotions.cart_rules.index"));

    let cart_rule = CartRule::query()
        .order_by(CartRule::id.desc())
        .first()
        .await?
        .expect("a cart rule was stored");

    assert!(cart_rule.status);
    assert!(cart_rule.apply_to_shipping);
    assert!(cart_rule.free_shipping);
    assert!(cart_rule.end_other_rules);
    Ok(())
}

#[laravel::test]
async fn should_persist_disabled_boolean_fields_when_updating_a_cart_rule(app: Application) -> laravel::Result<()> {
    let mut cart_rule = create_cart_rule().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.marketing.promotions.cart_rules.update",
        vec![cart_rule.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": cart_rule.name,
        "channels": [1],
        "customer_groups": [1, 2, 3],
        "discount_amount": 10,
        "coupon_type": 0,
        "action_type": "by_percent",
        "status": 0,
        "apply_to_shipping": 0,
        "free_shipping": 0,
        "end_other_rules": 0,
        "starts_from": "",
        "ends_till": "",
    }))
    .await
    .assert_redirect_to(route("admin.marketing.promotions.cart_rules.index"));

    cart_rule.refresh().await?;

    assert!(!cart_rule.status);
    assert!(!cart_rule.apply_to_shipping);
    assert!(!cart_rule.free_shipping);
    assert!(!cart_rule.end_other_rules);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let cart_rule = create_cart_rule().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.marketing.promotions.cart_rules.update",
        vec![cart_rule.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["name"])
    .assert_invalid(&["channels"])
    .assert_invalid(&["customer_groups"])
    .assert_invalid(&["coupon_type"])
    .assert_invalid(&["action_type"])
    .assert_invalid(&["discount_amount"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_cart_rule(app: Application) -> laravel::Result<()> {
    let cart_rule = create_cart_rule().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.marketing.promotions.cart_rules.delete",
            vec![cart_rule.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.cart-rules.delete-success", &[]),
    );

    app.assert_database_missing("cart_rules", json!({ "id": cart_rule.id }))
        .await;
    Ok(())
}

// Coupon Generation

#[laravel::test]
async fn should_generate_coupon_codes_for_a_cart_rule(app: Application) -> laravel::Result<()> {
    let cart_rule = create_auto_generated_coupon_rule().await?;

    let admin = login_as_admin().await?;

    let response = app
        .post(route_with(
            "admin.marketing.promotions.cart_rules.coupons.store",
            vec![cart_rule.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({
            "coupon_qty": 3,
            "code_length": 12,
            "code_format": "alphanumeric",
            "code_prefix": "",
            "code_suffix": "",
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.promotions.cart-rules-coupons.success",
            &[("name", "Cart rule coupons")],
        ),
    );

    let coupons = CartRuleCoupon::query()
        .filter(CartRuleCoupon::cart_rule_id.eq(cart_rule.id))
        .count()
        .await?;
    assert_eq!(coupons, 3);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_coupon_generation_fields_are_missing(app: Application) -> laravel::Result<()> {
    let cart_rule = create_auto_generated_coupon_rule().await?;

    let admin = login_as_admin().await?;

    app.post(route_with(
        "admin.marketing.promotions.cart_rules.coupons.store",
        vec![cart_rule.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["coupon_qty"])
    .assert_invalid(&["code_length"])
    .assert_invalid(&["code_format"]);
    Ok(())
}

#[laravel::test]
async fn should_delete_a_generated_coupon_code(app: Application) -> laravel::Result<()> {
    let cart_rule = create_auto_generated_coupon_rule().await?;

    let coupon = create!(CartRuleCoupon::factory() {
        cart_rule_id: cart_rule.id,
        is_primary: false,
    })
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.marketing.promotions.cart_rules.coupons.delete",
            vec![coupon.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.cart-rules-coupons.delete-success", &[]),
    );

    app.assert_database_missing("cart_rule_coupons", json!({ "id": coupon.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_mass_delete_generated_coupon_codes(app: Application) -> laravel::Result<()> {
    let cart_rule = create_auto_generated_coupon_rule().await?;

    let cart_rule_id = cart_rule.id;
    let coupons = CartRuleCoupon::factory()
        .count(2)
        .state(move |coupon, _| coupon.cart_rule_id(cart_rule_id).is_primary(false))
        .create()
        .await?;

    let admin = login_as_admin().await?;

    let response = app
        .post(route("admin.marketing.promotions.cart_rules.coupons.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": coupons.iter().map(|coupon| coupon.id).collect::<Vec<_>>(),
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.promotions.cart-rules-coupons.mass-delete-success",
            &[],
        ),
    );

    for coupon in &coupons {
        app.assert_database_missing("cart_rule_coupons", json!({ "id": coupon.id }))
            .await;
    }
    Ok(())
}
