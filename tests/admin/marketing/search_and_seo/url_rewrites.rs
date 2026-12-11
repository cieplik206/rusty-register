//! Port of `packages/Webkul/Admin/tests/Feature/Marketing/SearchAndSeo/UrlRewritesTest.php`.

use app::models::marketing::URLRewrite;
use app::support::core;
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `core()->getCurrentLocale()->code`.
async fn current_locale() -> laravel::Result<String> {
    Ok(core::load()
        .await?
        .current_locale()
        .expect("a current locale")
        .code
        .clone())
}

/// The URL rewrite fields with random values: an entity type, request and target paths, a
/// redirect type, and the current locale.
async fn rewrite_fields() -> laravel::Result<Value> {
    Ok(json!({
        "entity_type": fake(|f| *f.pick(&["product", "category", "cms_page"])),
        "request_path": fake(|f| f.url()),
        "target_path": fake(|f| f.url()),
        "redirect_type": fake(|f| *f.pick(&[301, 302])),
        "locale": current_locale().await?,
    }))
}

// Index

#[laravel::test]
async fn should_return_the_url_rewrites_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.search_seo.url_rewrites.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.url-rewrites.index.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.url-rewrites.index.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_url_rewrites_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.marketing.search_seo.url_rewrites.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_url_rewrite(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let fields = rewrite_fields().await?;

    let response = app
        .post(route("admin.marketing.search_seo.url_rewrites.store"))
        .with_session(admin_session(&admin))
        .json(fields.clone())
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.url-rewrites.index.create.success", &[]),
    );

    app.assert_database_has(
        "url_rewrites",
        json!({
            "entity_type": fields["entity_type"],
            "request_path": fields["request_path"],
            "target_path": fields["target_path"],
            "redirect_type": fields["redirect_type"],
            "locale": fields["locale"],
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.search_seo.url_rewrites.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["entity_type"])
        .assert_invalid(&["request_path"])
        .assert_invalid(&["target_path"])
        .assert_invalid(&["redirect_type"])
        .assert_invalid(&["locale"]);
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_url_rewrite(app: Application) -> laravel::Result<()> {
    let rewrite = URLRewrite::factory().create().await?;

    let admin = login_as_admin().await?;

    let mut fields = rewrite_fields().await?;
    fields["id"] = json!(rewrite.id);

    let response = app
        .put(route("admin.marketing.search_seo.url_rewrites.update"))
        .with_session(admin_session(&admin))
        .json(fields.clone())
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.url-rewrites.index.edit.success", &[]),
    );

    app.assert_database_has(
        "url_rewrites",
        json!({
            "id": rewrite.id,
            "entity_type": fields["entity_type"],
            "redirect_type": fields["redirect_type"],
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let rewrite = URLRewrite::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.marketing.search_seo.url_rewrites.update",
        vec![rewrite.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["entity_type"])
    .assert_invalid(&["request_path"])
    .assert_invalid(&["target_path"])
    .assert_invalid(&["redirect_type"])
    .assert_invalid(&["locale"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_url_rewrite(app: Application) -> laravel::Result<()> {
    let rewrite = URLRewrite::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.marketing.search_seo.url_rewrites.delete",
            vec![rewrite.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.search-seo.url-rewrites.index.edit.delete-success",
            &[],
        ),
    );

    app.assert_database_missing("url_rewrites", json!({ "id": rewrite.id }))
        .await;
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_url_rewrites(app: Application) -> laravel::Result<()> {
    let rewrites = URLRewrite::factory().count(2).create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .post(route("admin.marketing.search_seo.url_rewrites.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": rewrites.iter().map(|rewrite| rewrite.id).collect::<Vec<_>>(),
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.search-seo.url-rewrites.index.datagrid.mass-delete-success",
            &[],
        ),
    );

    for rewrite in &rewrites {
        app.assert_database_missing("url_rewrites", json!({ "id": rewrite.id }))
            .await;
    }
    Ok(())
}
