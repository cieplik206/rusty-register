//! Port of `packages/Webkul/Admin/tests/Feature/Marketing/SearchAndSeo/SearchSynonymsTest.php`.

use app::models::marketing::SearchSynonym;
use app::support::translator::trans;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

// Index

#[laravel::test]
async fn should_return_the_search_synonyms_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.search_seo.search_synonyms.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.search-synonyms.index.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.search-synonyms.index.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_search_synonyms_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.marketing.search_seo.search_synonyms.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_search_synonym(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let name = fake(|f| f.words(2));
    let terms = "sneakers, trainers, running shoes";

    let response = app
        .post(route("admin.marketing.search_seo.search_synonyms.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "name": name, "terms": terms }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.search-seo.search-synonyms.index.create.success",
            &[],
        ),
    );

    app.assert_database_has("search_synonyms", json!({ "name": name, "terms": terms }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.search_seo.search_synonyms.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["terms"]);
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_search_synonym(app: Application) -> laravel::Result<()> {
    let synonym = SearchSynonym::factory().create().await?;

    let admin = login_as_admin().await?;

    let terms = "laptop, notebook, ultrabook";

    let response = app
        .put(route("admin.marketing.search_seo.search_synonyms.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "id": synonym.id, "name": synonym.name, "terms": terms }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.search-seo.search-synonyms.index.edit.success",
            &[],
        ),
    );

    app.assert_database_has("search_synonyms", json!({ "id": synonym.id, "terms": terms }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let synonym = SearchSynonym::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.marketing.search_seo.search_synonyms.update",
        vec![synonym.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["name"])
    .assert_invalid(&["terms"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_search_synonym(app: Application) -> laravel::Result<()> {
    let synonym = SearchSynonym::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.marketing.search_seo.search_synonyms.delete",
            vec![synonym.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.search-seo.search-synonyms.index.edit.delete-success",
            &[],
        ),
    );

    app.assert_database_missing("search_synonyms", json!({ "id": synonym.id }))
        .await;
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_search_synonyms(app: Application) -> laravel::Result<()> {
    let synonyms = SearchSynonym::factory().count(2).create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .post(route("admin.marketing.search_seo.search_synonyms.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": synonyms.iter().map(|synonym| synonym.id).collect::<Vec<_>>(),
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.search-seo.search-synonyms.index.datagrid.mass-delete-success",
            &[],
        ),
    );

    for synonym in &synonyms {
        app.assert_database_missing("search_synonyms", json!({ "id": synonym.id }))
            .await;
    }
    Ok(())
}
