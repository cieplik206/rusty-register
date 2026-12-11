//! Port of `packages/Webkul/Admin/tests/Feature/Marketing/SearchAndSeo/SearchTermTest.php`.

use app::models::marketing::SearchTerm;
use app::support::core;
use app::support::translator::trans;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `core()->getDefaultChannel()->id` and `core()->getCurrentLocale()->code`.
async fn default_channel_and_current_locale() -> laravel::Result<(u32, String)> {
    let core = core::load().await?;

    let channel_id = core.default_channel().expect("a default channel").id;
    let locale = core.current_locale().expect("a current locale").code.clone();

    Ok((channel_id, locale))
}

// Index

#[laravel::test]
async fn should_return_the_search_terms_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.search_seo.search_terms.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.search-terms.index.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.search-terms.index.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_search_terms_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.marketing.search_seo.search_terms.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_search_term(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let term = fake(|f| f.word());
    let url = fake(|f| f.url());
    let (channel_id, locale) = default_channel_and_current_locale().await?;

    let response = app
        .post(route("admin.marketing.search_seo.search_terms.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "term": term,
            "redirect_url": url,
            "channel_id": channel_id,
            "locale": locale,
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.search-terms.index.create.success", &[]),
    );

    app.assert_database_has(
        "search_terms",
        json!({
            "term": term,
            "redirect_url": url,
            "channel_id": channel_id,
            "locale": locale,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.search_seo.search_terms.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["term"])
        .assert_invalid(&["channel_id"])
        .assert_invalid(&["locale"]);
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_search_term(app: Application) -> laravel::Result<()> {
    let search_term = SearchTerm::factory().create().await?;

    let admin = login_as_admin().await?;

    let term = fake(|f| f.word());
    let (channel_id, locale) = default_channel_and_current_locale().await?;

    let response = app
        .put(route("admin.marketing.search_seo.search_terms.update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": search_term.id,
            "term": term,
            "channel_id": channel_id,
            "locale": locale,
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.search-terms.index.edit.success", &[]),
    );

    app.assert_database_has("search_terms", json!({ "id": search_term.id, "term": term }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let search_term = SearchTerm::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.marketing.search_seo.search_terms.update",
        vec![search_term.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["term"])
    .assert_invalid(&["channel_id"])
    .assert_invalid(&["locale"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_search_term(app: Application) -> laravel::Result<()> {
    let search_term = SearchTerm::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.marketing.search_seo.search_terms.delete",
            vec![search_term.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.search-seo.search-terms.index.edit.delete-success",
            &[],
        ),
    );

    app.assert_database_missing("search_terms", json!({ "id": search_term.id }))
        .await;
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_search_terms(app: Application) -> laravel::Result<()> {
    let search_terms = SearchTerm::factory().count(2).create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .post(route("admin.marketing.search_seo.search_terms.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": search_terms.iter().map(|search_term| search_term.id).collect::<Vec<_>>(),
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.search-seo.search-terms.index.datagrid.mass-delete-success",
            &[],
        ),
    );

    for search_term in &search_terms {
        app.assert_database_missing("search_terms", json!({ "id": search_term.id }))
            .await;
    }
    Ok(())
}
