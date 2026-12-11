use laravel::{db, testing::prelude::*};
use serde_json::json;

#[laravel::test]
async fn draft_translation_alias_and_revision(app: Application) -> laravel::Result<()> {
    let admin = crate::support::login_as_admin().await?;
    let session = crate::support::admin_session(&admin);
    let mut entry = json!({"locale":"en","slug":"test-article","title":"Test article","content":"<p>Some text</p><!-- article-section --><p>More text</p><script>unexpected_script()</script>","products":["example-sku"]});
    app.post("/admin/blog/preview")
        .with_session(session.clone())
        .json(entry.clone())
        .await
        .assert_ok()
        .assert_see("Test article")
        .assert_dont_see("unexpected_script");
    app.post("/admin/blog/posts")
        .with_session(session.clone())
        .json(entry.clone())
        .await
        .assert_ok();
    let id = db::query!("SELECT post_id FROM blog_post_urls WHERE slug='test-article'")
        .scalar::<u32>()
        .await?
        .unwrap();
    let content = db::query!("SELECT content FROM blog_post_translations WHERE post_id={id} AND locale='en'")
        .scalar::<String>()
        .await?
        .unwrap();
    assert!(content.contains("<!-- article-section -->"));
    assert!(!content.contains("unexpected_script"));
    let path = format!("/admin/blog/posts/{id}");
    app.get("/en/blog/posts/test-article").await.assert_not_found();
    db::query!("UPDATE blog_post_products SET position=12 WHERE post_id={id}")
        .update()
        .await?;
    entry["ready"] = json!(true);
    entry["state"] = json!("enabled");
    entry["revision"] = json!(1);
    entry["starts_on"] = json!("2020-01-01");
    app.put(&path)
        .with_session(session.clone())
        .json(entry.clone())
        .await
        .assert_ok();
    app.put(&path)
        .with_session(session.clone())
        .json(entry.clone())
        .await
        .assert_status(409);
    assert_eq!(
        db::query!("SELECT position FROM blog_post_products WHERE post_id={id}")
            .scalar::<i32>()
            .await?,
        Some(12)
    );
    app.get("/en/blog/posts/test-article")
        .await
        .assert_ok()
        .assert_see("Test article")
        .assert_dont_see("unexpected_script");
    app.get("/pl/blog/posts/test-article").await.assert_not_found();
    app.get("/en/blog/rss.xml").await.assert_ok().assert_see("Test article");
    entry["slug"] = json!("renamed");
    entry["revision"] = json!(2);
    entry.as_object_mut().unwrap().remove("products");
    app.put(&path).with_session(session).json(entry).await.assert_ok();
    app.get("/en/blog/posts/test-article")
        .await
        .assert_status(301)
        .assert_redirect_to("/en/blog/posts/renamed");
    assert_eq!(
        db::query!("SELECT sku FROM blog_post_products WHERE post_id={id}")
            .scalar::<String>()
            .await?
            .as_deref(),
        Some("example-sku")
    );
    Ok(())
}

#[laravel::test]
async fn read_permission_does_not_grant_editorial_actions(app: Application) -> laravel::Result<()> {
    let reader = crate::support::login_as_admin_with_permissions(&["blog"]).await?;
    let session = crate::support::admin_session(&reader);
    app.get("/admin/blog/posts")
        .with_session(session.clone())
        .await
        .assert_ok();
    app.post("/admin/blog/posts")
        .with_session(session.clone())
        .json(json!({"locale":"en","slug":"item","title":"Item","content":"<p>Text</p>"}))
        .await
        .assert_status(403);
    app.post("/admin/blog/preview")
        .with_session(session)
        .json(json!({"locale":"en","title":"Preview","content":"<p>Text</p>"}))
        .await
        .assert_status(403);
    Ok(())
}

#[laravel::test]
async fn media_and_category_relations_survive_edits(app: Application) -> laravel::Result<()> {
    let editor = crate::support::login_as_admin().await?;
    let session = crate::support::admin_session(&editor);
    let _disk = laravel::storage::fake(&app.config().filesystems.default)?;
    app.post("/admin/blog/media")
        .with_session(session.clone())
        .attach(
            "file",
            laravel::http::client::Attachment::fake_image("cover.png", 40, 40),
        )
        .await
        .assert_ok();
    app.get("/admin/blog/media?q=cover")
        .with_session(session.clone())
        .await
        .assert_ok()
        .assert_see("cover.png");
    let category = json!({"name":"Guides","admin_name":"Guides","locale":"en","slug":"guides","ready":true});
    let res = app
        .post("/admin/blog/categories")
        .with_session(session.clone())
        .json(category)
        .await;
    res.assert_ok();
    let category = res.json()["id"].as_u64().unwrap();
    let mut entry = json!({"locale":"en","slug":"article","title":"Guide","content":"<p>Text</p>","ready":true,"state":"enabled","starts_on":"2020-03-29","categories":[category],"primary_category":category});
    let res = app
        .post("/admin/blog/posts")
        .with_session(session.clone())
        .json(entry.clone())
        .await;
    res.assert_ok();
    let post = res.json()["id"].as_u64().unwrap();
    app.get("/en/blog/categories/guides")
        .await
        .assert_ok()
        .assert_see("Guide");
    app.delete(format!("/admin/blog/categories/{category}"))
        .with_session(session.clone())
        .json(json!({"revision":1}))
        .await
        .assert_ok();
    app.get("/en/blog/posts/article").await.assert_ok();
    entry["ends_on"] = json!("2020-03-29");
    entry["revision"] = json!(1);
    app.put(format!("/admin/blog/posts/{post}"))
        .with_session(session)
        .json(entry)
        .await
        .assert_status(422);
    Ok(())
}

#[laravel::test]
async fn placements_link_modes_and_schedule_boundaries(app: Application) -> laravel::Result<()> {
    let editor = crate::support::login_as_admin().await?;
    let session = crate::support::admin_session(&editor);
    let mut entry = json!({"locale":"en","slug":"bulletin","title":"A short bulletin","content":"<p>Text</p>","ready":true,"state":"enabled","on_blog":false,"on_news":true,"on_home":true,"starts_on":"2020-01-01","link_mode":"external","external_url":"https://example.org/bulletin"});
    let created = app
        .post("/admin/blog/posts")
        .with_session(session.clone())
        .json(entry.clone())
        .await;
    created.assert_ok();
    let id = created.json()["id"].as_u64().unwrap() as i64;
    app.get("/en/blog/news")
        .await
        .assert_ok()
        .assert_see("https://example.org/bulletin");
    app.get("/en/blog/")
        .await
        .assert_ok()
        .assert_dont_see("A short bulletin");
    app.get("/en/blog/posts/bulletin").await.assert_not_found();
    app.get("/").await.assert_ok().assert_see("A short bulletin");
    entry["link_mode"] = json!("static");
    entry["revision"] = json!(1);
    app.put(format!("/admin/blog/posts/{id}"))
        .with_session(session)
        .json(entry)
        .await
        .assert_ok();
    app.get("/en/blog/news")
        .await
        .assert_ok()
        .assert_see("A short bulletin")
        .assert_dont_see("https://example.org/bulletin");
    db::query!("UPDATE blog_posts SET ends_on=(now() AT TIME ZONE timezone)::date WHERE id={id}")
        .update()
        .await?;
    app.get("/en/blog/news")
        .await
        .assert_ok()
        .assert_dont_see("A short bulletin");
    assert_eq!(
        db::query!("SELECT count(*) FROM blog_public_posts WHERE id={id}")
            .scalar::<i64>()
            .await?,
        Some(0)
    );
    Ok(())
}
