//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Marketing/Promotions/CartRuleAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_cart_rules_with_marketing_promotions_cart_rules_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin =
        login_as_admin_with_permissions(&["marketing", "marketing.promotions", "marketing.promotions.cart_rules"])
            .await?;

    app.get(route("admin.marketing.promotions.cart_rules.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_creating_a_cart_rule_with_marketing_promotions_cart_rules_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&[
        "marketing",
        "marketing.promotions",
        "marketing.promotions.cart_rules",
        "marketing.promotions.cart_rules.create",
    ])
    .await?;

    app.get(route("admin.marketing.promotions.cart_rules.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_cart_rules_without_marketing_promotions_cart_rules_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.marketing.promotions.cart_rules.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_cart_rule_creation_without_marketing_promotions_cart_rules_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin =
        login_as_admin_with_permissions(&["marketing", "marketing.promotions", "marketing.promotions.cart_rules"])
            .await?;

    app.get(route("admin.marketing.promotions.cart_rules.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
