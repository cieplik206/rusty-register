//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Sales/InvoiceAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_invoices_index_with_sales_invoices_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["sales", "sales.invoices"]).await?;

    app.get(route("admin.sales.invoices.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_invoices_index_without_sales_invoices_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.sales.invoices.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
