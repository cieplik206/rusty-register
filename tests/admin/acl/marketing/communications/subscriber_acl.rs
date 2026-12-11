//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Marketing/Communications/SubscriberAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_subscribers_with_marketing_communications_subscribers_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&[
        "marketing",
        "marketing.communications",
        "marketing.communications.subscribers",
    ])
    .await?;

    app.get(route("admin.marketing.communications.subscribers.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_subscribers_without_marketing_communications_subscribers_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.marketing.communications.subscribers.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
