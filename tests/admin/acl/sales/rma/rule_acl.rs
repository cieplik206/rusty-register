//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Sales/Rma/RuleAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_rma_rules_with_sales_rma_rules_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["sales", "sales.rma", "sales.rma.rules"]).await?;

    app.get(route("admin.sales.rma.rules.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_rma_rules_without_sales_rma_rules_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.sales.rma.rules.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
