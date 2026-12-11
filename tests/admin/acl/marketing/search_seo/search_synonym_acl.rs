//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Marketing/SearchSeo/SearchSynonymAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_search_synonyms_with_marketing_search_seo_search_synonyms_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&[
        "marketing",
        "marketing.search_seo",
        "marketing.search_seo.search_synonyms",
    ])
    .await?;

    app.get(route("admin.marketing.search_seo.search_synonyms.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_search_synonyms_without_marketing_search_seo_search_synonyms_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.marketing.search_seo.search_synonyms.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
