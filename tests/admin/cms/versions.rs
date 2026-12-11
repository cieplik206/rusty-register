use crate::support::{admin_session, login_as_admin_with_permissions, route_with};
use app::cms::{documents, versions};
use app::models::cms::{Page, PageTranslation};
use app::models::sales::Order;
use app::sales::order_creation;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn publishing_a_draft_is_scoped_to_its_language_and_leaves_the_previous_text_in_history(
    app: Application,
) -> laravel::Result<()> {
    let editor = login_as_admin_with_permissions(&["cms.edit"]).await?;
    let page = Page::factory().create().await?;
    page.channels().sync([1_u32]).await?;
    let old=create!(PageTranslation::factory(){cms_page_id:page.id,locale:"en",url_key:"english-rules",page_title:"Previous"}).await?;
    let fr=create!(PageTranslation::factory(){cms_page_id:page.id,locale:"fr",url_key:"autres-regles",page_title:"Autres"}).await?;
    let draft = app
        .post(route_with("admin.cms.versions.draft", vec![page.id.into()]))
        .with_session(admin_session(&editor))
        .json(json!({
            "locale":"en","content":{"page_title":"Current","url_key":"english-rules","html_content":"<p>New text</p>"}
        }))
        .await;
    draft
        .assert_ok()
        .assert_json_path("number", 2)
        .assert_json_path("status", "draft");
    assert_eq!(
        versions::published(page.id, 1, "en").await?.unwrap().content["page_title"],
        "Previous"
    );
    let id = draft.json()["id"].as_u64().unwrap() as u32;
    app.put(route_with(
        "admin.cms.versions.publish",
        vec![page.id.into(), id.into()],
    ))
    .with_session(admin_session(&editor))
    .json(json!({}))
    .await
    .assert_ok()
    .assert_json_path("status", "published");
    assert_eq!(PageTranslation::find_or_fail(old.id).await?.page_title, "Current");
    assert_eq!(PageTranslation::find_or_fail(fr.id).await?.page_title, "Autres");
    let history = versions::history(page.id, "en").await?;
    assert_eq!(history[1].status, "archived");
    assert_eq!(history[1].content["page_title"], "Previous");
    assert!(versions::published(page.id, 9999, "en").await?.is_none());
    Ok(())
}

#[laravel::test]
async fn an_order_requires_its_channels_current_documents_and_keeps_the_accepted_text(
    _app: Application,
) -> laravel::Result<()> {
    let page = Page::factory().create().await?;
    page.channels().sync([1u32]).await?;
    create!(PageTranslation::factory(){cms_page_id:page.id,locale:"en",url_key:"store-policy",page_title:"Policy 1"})
        .await?;
    documents::assign(1, "policy", page.id, true).await?;
    let required = documents::required(1, "en").await?;
    let first = required[0].version.id;
    let mut payload =
        json!({"channel_id":1,"document_locale":"en","payment":{"method":"cash"},"billing_address":{},"items":[]});
    let count = Order::query().count().await?;
    assert!(order_creation::create(&payload).await.is_err());
    assert_eq!(Order::query().count().await?, count);
    payload["accepted_document_versions"] = json!([first]);
    let order = order_creation::create(&payload).await?;
    let draft = versions::draft(
        page.id,
        "en",
        serde_json::from_value(
            json!({"page_title":"Policy 2","url_key":"store-policy","html_content":"<p>Edited</p>"}),
        )?,
    )
    .await?;
    versions::publish(page.id, draft.id).await?;
    assert!(order_creation::create(&payload).await.is_err());
    let saved = documents::for_order(order.id).await?;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].version_id, first);
    assert_eq!(saved[0].content["page_title"], "Policy 1");
    assert_eq!(saved[0].role, "policy");
    Ok(())
}
