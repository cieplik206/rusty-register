pub mod admin;
pub mod categories;
mod media;
use crate::support::{core, purify, views::composed};
use laravel::{container::Registrar, db, prelude::*};
use serde_json::{Value, json};

pub fn register(app: &mut Registrar) {
    admin::register(app);
    if !app
        .config()
        .section::<crate::config::bagisto::Bagisto>()
        .blog_register_public_routes
    {
        return;
    }
    let path = app
        .config()
        .section::<crate::config::bagisto::Bagisto>()
        .blog_path
        .trim_matches('/')
        .to_owned();
    app.routing().web(move |route| {
        route
            .middleware(crate::http::middleware::shop::shop)
            .middleware(crate::http::middleware::maintenance::prevent_requests_during_maintenance)
            .prefix(&format!("/{{locale}}/{path}"))
            .group(|route| {
                route.get("/", index);
                route.get("/news", news);
                route.get("/rss.xml", rss);
                route.get("/posts/{slug}", article);
                route.get("/categories/{slug}", category);
            });
    });
}

fn prefix() -> String {
    laravel::config()
        .section::<crate::config::bagisto::Bagisto>()
        .blog_path
        .trim_matches('/')
        .to_owned()
}

pub fn article_path(locale: &str, slug: &str) -> String {
    laravel::config()
        .section::<crate::config::bagisto::Bagisto>()
        .blog_article_path
        .as_ref()
        .map(|pattern| pattern.replace("{locale}", locale).replace("{slug}", slug))
        .unwrap_or_else(|| format!("/{locale}/{}/posts/{slug}", prefix()))
}

fn category_path(locale: &str, slug: &str) -> String {
    laravel::config()
        .section::<crate::config::bagisto::Bagisto>()
        .blog_category_path
        .as_ref()
        .map(|pattern| pattern.replace("{locale}", locale).replace("{slug}", slug))
        .unwrap_or_else(|| format!("/{locale}/{}/categories/{slug}", prefix()))
}
fn storefront_channel(locale: &str) -> laravel::Result<String> {
    let core = core::current();
    let channel = core.current_channel().ok_or_else(|| laravel::abort(404))?;
    if !core.channel_locales(channel).iter().any(|l| l.code == locale) {
        return Err(laravel::abort(404));
    }
    crate::support::translator::set_locale(locale);
    Ok(channel.code.clone())
}

fn channel() -> laravel::Result<String> {
    core::current()
        .current_channel()
        .map(|c| c.code.clone())
        .ok_or_else(|| laravel::abort(404))
}

async fn listing(locale: String, surface: &str, category_id: Option<u32>) -> laravel::Result<Response> {
    let channel = storefront_channel(&locale)?;
    let mut posts = db::query!("SELECT to_jsonb(p)-'content' AS item FROM blog_public_posts p
        WHERE channel={channel} AND locale={locale} AND CASE WHEN {surface}='news' THEN on_news ELSE on_blog END
        AND ({category_id}::integer IS NULL OR EXISTS (SELECT 1 FROM blog_post_categories c WHERE c.post_id=p.id AND c.category_id={category_id}))
        ORDER BY starts_on DESC,id DESC LIMIT 50").select().await?.into_iter()
        .map(|r| r.try_get::<Value>("item")).collect::<std::result::Result<Vec<_>,_>>()?;
    for post in &mut posts {
        post["url"] = match post["link_mode"].as_str() {
            Some("article") => json!(article_path(&locale, post["slug"].as_str().unwrap_or_default())),
            Some("external") => post["external_url"].clone(),
            _ => Value::Null,
        };
    }
    if surface == "rss" {
        for post in &mut posts {
            if post["link_mode"] == "article" {
                post["url"] = json!(laravel::url::to(post["url"].as_str().unwrap_or_default()));
            }
        }
    }
    let base = format!("/{locale}/{}", prefix());
    let data = json!({"posts":posts,"base":base,"absolute":laravel::url::to(&base),"surface":surface});
    if surface == "rss" {
        return Ok(composed("shop.blog.rss", data)
            .into_response()
            .with_header("content-type", "application/rss+xml; charset=utf-8"));
    }
    let mut data = data;
    let categories=db::query!("SELECT t.category_id,t.name,t.description,t.meta_title,t.meta_description,u.slug
        FROM blog_category_translations t JOIN blog_category_urls u USING(channel,locale,category_id)
        WHERE t.channel={channel} AND t.locale={locale} AND t.ready AND u.is_current AND
        (t.category_id={category_id} OR EXISTS(SELECT 1 FROM blog_post_categories c JOIN blog_public_posts p ON p.id=c.post_id
        WHERE c.category_id=t.category_id AND p.locale=t.locale AND p.on_blog)) ORDER BY t.name,t.category_id")
        .select().await?.into_iter().map(|row|{
            let id=row.try_get::<u32>("category_id")?;let slug=row.try_get::<String>("slug")?;
            Ok::<_,laravel::Error>(json!({"id":id,"name":row.try_get::<String>("name")?,"description":row.try_get::<String>("description")?,"meta_title":row.try_get::<String>("meta_title")?,"meta_description":row.try_get::<String>("meta_description")?,"url":category_path(&locale,&slug)}))
        }).collect::<laravel::Result<Vec<_>>>()?;
    data["category"] = category_id
        .and_then(|id| {
            categories
                .iter()
                .find(|c| c["id"].as_u64() == Some(u64::from(id)))
                .cloned()
        })
        .unwrap_or(Value::Null);
    data["categories"] = json!(categories);
    Ok(composed("shop.blog.index", data).into_response())
}

pub async fn index(Params(locale): Params<String>) -> laravel::Result<Response> {
    listing(locale, "blog", None).await
}
pub async fn news(Params(locale): Params<String>) -> laravel::Result<Response> {
    listing(locale, "news", None).await
}
pub async fn rss(Params(locale): Params<String>) -> laravel::Result<Response> {
    listing(locale, "rss", None).await
}

pub async fn category(Params((locale, slug)): Params<(String, String)>) -> laravel::Result<Response> {
    let channel = storefront_channel(&locale)?;
    let row=db::query!("SELECT c.id,u.slug FROM blog_categories c JOIN blog_category_translations t ON t.category_id=c.id
        JOIN blog_category_urls a ON (a.channel,a.locale,a.category_id)=(t.channel,t.locale,t.category_id)
        JOIN blog_category_urls u ON (u.channel,u.locale,u.category_id)=(t.channel,t.locale,t.category_id) AND u.is_current
        JOIN channels ch ON ch.code=c.channel JOIN locales l ON l.code=t.locale JOIN channel_locales cl ON cl.channel_id=ch.id AND cl.locale_id=l.id
        WHERE c.channel={channel} AND t.locale={locale} AND t.ready AND a.slug={slug}").select_one().await?.ok_or_else(||laravel::abort(404))?;
    let current: String = row.try_get("slug")?;
    if current != slug {
        return Ok(Redirect::to(category_path(&locale, &current))
            .status(301)
            .into_response());
    }
    listing(locale, "blog", Some(row.try_get("id")?)).await
}

pub async fn article(Params((locale, slug)): Params<(String, String)>) -> laravel::Result<Response> {
    let channel = storefront_channel(&locale)?;
    let mut post=db::query!("SELECT to_jsonb(p) FROM blog_public_posts p JOIN blog_post_urls u ON (u.channel,u.locale,u.post_id)=(p.channel,p.locale,p.id)
        WHERE p.channel={channel} AND p.locale={locale} AND u.slug={slug} AND p.link_mode='article'").scalar::<Value>().await?.ok_or_else(||laravel::abort(404))?;
    let path = article_path(&locale, post["slug"].as_str().unwrap_or_default());
    if post["slug"] != slug {
        return Ok(Redirect::to(path).status(301).into_response());
    }
    post["content"] = json!(purify::clean(post["content"].as_str().unwrap_or_default()));
    let id = post["id"].as_i64().ok_or_else(|| laravel::abort(500))?;
    let products = article_products(&channel, &locale, Some(id), &[]).await?;
    let translations=db::query!("SELECT locale,slug FROM blog_public_posts WHERE id={id} AND channel={channel} AND link_mode='article' ORDER BY locale").select().await?.into_iter()
        .map(|r| {let locale:String=r.try_get("locale")?;let slug:String=r.try_get("slug")?;Ok::<_,laravel::Error>(json!({"locale":locale,"url":laravel::url::to(&article_path(&locale,&slug))}))}).collect::<laravel::Result<Vec<_>>>()?;
    let absolute = laravel::url::to(&path);
    let canonical = post["canonical"]
        .as_str()
        .filter(|v| !v.is_empty())
        .unwrap_or(&absolute);
    let graph = json!({"@context":"https://schema.org","@graph":[{"@type":"Article","headline":post["title"],"url":canonical,"datePublished":post["starts_on"],"author":{"@type":"Person","name":post["author"]}},
        {"@type":"BreadcrumbList","itemListElement":[{"@type":"ListItem","position":1,"name":"Blog","item":laravel::url::to(&format!("/{locale}/{}",prefix()))},{"@type":"ListItem","position":2,"name":post["title"],"item":canonical}]}]});
    let structured = graph
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026");
    Ok(composed("shop.blog.article", json!({"post":post,"absolute":absolute,"products":products,"translations":translations,"structured":structured})).into_response())
}

fn valid_slug(slug: &str) -> bool {
    slug.len() <= 180
        && slug
            .split('-')
            .all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}
async fn check_locale(channel: &str, locale: &str) -> laravel::Result<()> {
    let enabled=db::query!("SELECT EXISTS(SELECT 1 FROM channel_locales cl JOIN channels c ON c.id=cl.channel_id JOIN locales l ON l.id=cl.locale_id WHERE c.code={channel} AND l.code={locale})").scalar::<bool>().await?;
    if enabled != Some(true) {
        return Err(laravel::abort(422));
    }
    Ok(())
}

pub(crate) async fn cards(channel: &str, locale: &str, sku: Option<&str>) -> laravel::Result<Vec<Value>> {
    db::query!("SELECT p.title,p.excerpt,p.image,p.image_alt,p.link_mode,p.external_url,p.slug FROM blog_public_posts p
        WHERE channel={channel} AND locale={locale} AND CASE WHEN {sku}::text IS NULL THEN on_home ELSE EXISTS
        (SELECT 1 FROM blog_post_products r WHERE r.post_id=p.id AND r.sku={sku}) END ORDER BY starts_on DESC,id DESC LIMIT 20")
        .select().await?.into_iter().map(|r|{
            let mode:String=r.try_get("link_mode")?;
            let url=match mode.as_str(){"article"=>Some(article_path(locale,&r.try_get::<String>("slug")?)),"external"=>Some(r.try_get::<String>("external_url")?),_=>None};
            Ok(json!({"title":r.try_get::<String>("title")?,"excerpt":r.try_get::<String>("excerpt")?,"image":r.try_get::<String>("image")?,"alt":r.try_get::<String>("image_alt")?,"url":url}))
        }).collect()
}

pub(crate) async fn next_boundary(channel: &str) -> laravel::Result<Option<i64>> {
    db::query!("SELECT extract(epoch FROM min(b.at))::bigint FROM blog_posts p
        CROSS JOIN LATERAL (VALUES(p.starts_on::timestamp AT TIME ZONE p.timezone),(p.ends_on::timestamp AT TIME ZONE p.timezone)) AS b(at)
        WHERE channel={channel} AND state='enabled' AND b.at>now()").scalar::<Option<i64>>().await.map(Option::flatten)
}

async fn article_products(
    channel: &str,
    locale: &str,
    id: Option<i64>,
    skus: &[String],
) -> laravel::Result<Vec<Value>> {
    let skus = serde_json::to_string(skus)?;
    db::query!("WITH selected AS (SELECT sku,position FROM blog_post_products WHERE post_id={id} UNION ALL
        SELECT sku,n::integer FROM jsonb_array_elements_text({skus}::text::jsonb) WITH ORDINALITY AS s(sku,n) WHERE {id}::bigint IS NULL)
        SELECT COALESCE(f.name,pr.sku) AS name,f.url_key FROM selected r JOIN products pr ON pr.sku=r.sku
        JOIN product_flat f ON f.product_id=pr.id AND f.channel={channel} AND f.locale={locale}
        JOIN channels c ON c.code=f.channel JOIN product_channels pc ON pc.product_id=pr.id AND pc.channel_id=c.id
        WHERE f.status AND f.visible_individually AND f.url_key<>'' ORDER BY r.position")
        .select().await?.into_iter().map(|r|Ok(json!({"name":r.try_get::<String>("name")?,"url":format!("/{}",r.try_get::<String>("url_key")?.trim_start_matches('/'))}))).collect()
}
