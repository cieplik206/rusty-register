use super::channel;
use crate::{admin_ui, config::bagisto::Bagisto, support::purify};
use laravel::{container::Registrar, db, prelude::*};
use serde_json::{Value, json};

pub(super) fn register(app: &mut Registrar) {
    admin_ui::admin_routes(app, |r| {
        r.get("/blog", index);
        r.get("/blog/categories", super::categories::index);
        r.post("/blog/categories", super::categories::store);
        r.put("/blog/categories/{id}", super::categories::update);
        r.delete("/blog/categories/{id}", super::categories::destroy);
        r.get("/blog/posts", list);
        r.post("/blog/products/check", check_products);
        r.get("/blog/products", search_products);
        r.get("/blog/posts/{id}", show);
        r.post("/blog/posts", store);
        r.put("/blog/posts/{id}", update);
        r.delete("/blog/posts/{id}", destroy);
        r.post("/blog/preview", preview);
        r.post("/blog/media", super::media::store);
        r.get("/blog/media", super::media::index);
    });
}

async fn index() -> laravel::Result<Response> {
    admin_ui::authorize("blog")?;
    let channel = channel()?;
    let locales=db::query!("SELECT l.code FROM locales l JOIN channel_locales cl ON cl.locale_id=l.id JOIN channels c ON c.id=cl.channel_id WHERE c.code={channel} ORDER BY l.code").select().await?.into_iter().map(|r|r.try_get::<String>("code")).collect::<std::result::Result<Vec<_>,_>>()?;
    let prefix = laravel::config()
        .section::<Bagisto>()
        .admin_url
        .trim_matches('/')
        .to_owned();
    Ok(admin_ui::page(
        "admin.blog.index",
        json!({"locales":locales,"endpoint":format!("/{prefix}/blog").replace("//","/"),"publicPath":super::prefix()}),
    )
    .into_response())
}

#[laravel::query]
pub struct Filters {
    pub q: Option<String>,
    pub locale: Option<String>,
    pub page: Option<u32>,
    pub status: Option<String>,
    pub surface: Option<String>,
    pub category: Option<u32>,
    pub from: Option<String>,
    pub until: Option<String>,
    pub sort: Option<String>,
}

pub async fn list(Query(f): Query<Filters>) -> laravel::Result<Json<Value>> {
    admin_ui::authorize("blog")?;
    let channel = channel()?;
    let q = f.q.unwrap_or_default();
    let locale = f.locale;
    let offset = i64::from(f.page.unwrap_or(1).saturating_sub(1)) * 25;
    let status = f.status;
    let surface = f.surface;
    let category = f.category;
    let from = f.from;
    let until = f.until;
    let sort = f.sort.unwrap_or_default();
    for date in [&from, &until].into_iter().flatten() {
        if date.parse::<laravel::time::civil::Date>().is_err() {
            return Err(laravel::abort(422));
        }
    }
    let posts=db::query!("WITH entries AS (SELECT p.id,t.title,t.locale,t.image,u.slug,p.revision,p.starts_on,p.ends_on,
        (SELECT jsonb_agg(x.locale ORDER BY x.locale) FROM blog_post_translations x WHERE x.post_id=p.id) AS languages,
        (SELECT jsonb_agg(c.admin_name ORDER BY c.admin_name) FROM blog_post_categories pc JOIN blog_categories c ON pc.category_id=c.id WHERE pc.post_id=p.id) AS categories,
        CASE WHEN state='draft' THEN 'draft' WHEN state='disabled' THEN 'disabled' WHEN starts_on>(now() AT TIME ZONE timezone)::date THEN 'scheduled'
        WHEN ends_on<=(now() AT TIME ZONE timezone)::date THEN 'expired' WHEN t.ready THEN 'published' ELSE 'draft' END AS status
        FROM blog_posts p JOIN blog_post_translations t ON t.post_id=p.id JOIN blog_post_urls u ON (u.post_id,u.locale)=(p.id,t.locale) AND u.is_current
        WHERE p.channel={channel} AND ({locale}::text IS NULL OR t.locale={locale})
        AND ({category}::integer IS NULL OR EXISTS (SELECT 1 FROM blog_post_categories c WHERE c.category_id={category} AND c.post_id=p.id))
        AND ({from}::text IS NULL OR starts_on>={from}::text::date) AND ({until}::text IS NULL OR starts_on<={until}::text::date)
        AND CASE {surface}::text WHEN 'blog' THEN on_blog WHEN 'news' THEN on_news WHEN 'home' THEN on_home ELSE true END
        AND concat_ws(' ',t.title,u.slug,t.content) ILIKE '%'||{q}||'%')
        SELECT to_jsonb(e) AS item FROM entries e WHERE {status}::text IS NULL OR status={status} ORDER BY CASE WHEN {sort}='title' THEN title END,
        CASE WHEN {sort}='oldest' THEN starts_on END, starts_on DESC,id DESC,locale LIMIT 26 OFFSET {offset}").select().await?.into_iter().map(|r|r.try_get::<Value>("item")).collect::<std::result::Result<Vec<_>,_>>()?;
    Ok(Json(
        json!({"more":posts.len()>25,"posts":posts.into_iter().take(25).collect::<Vec<_>>()}),
    ))
}

pub async fn show(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    admin_ui::authorize("blog")?;
    let channel = channel()?;
    let post=db::query!("SELECT to_jsonb(p)||jsonb_build_object('translations',(SELECT jsonb_object_agg(t.locale,to_jsonb(t)||jsonb_build_object('slug',u.slug)) FROM blog_post_translations t JOIN blog_post_urls u ON (u.post_id,u.locale)=(t.post_id,t.locale) AND u.is_current WHERE t.post_id=p.id),
        'categories',COALESCE((SELECT jsonb_agg(category_id ORDER BY is_primary DESC,category_id) FROM blog_post_categories WHERE post_id=p.id),'[]'),'primary_category',(SELECT category_id FROM blog_post_categories WHERE post_id=p.id AND is_primary),'products',COALESCE((SELECT jsonb_agg(sku ORDER BY position) FROM blog_post_products WHERE post_id=p.id),'[]')) FROM blog_posts p WHERE channel={channel} AND id={id}").scalar::<Value>().await?.ok_or_else(||laravel::abort(404))?;
    Ok(Json(post))
}

#[laravel::input]
pub struct Entry {
    pub locale: String,
    pub slug: String,
    pub title: String,
    pub content: String,
    pub excerpt: Option<String>,
    pub revision: Option<u32>,
    pub author: Option<String>,
    pub starts_on: Option<String>,
    pub ends_on: Option<String>,
    pub state: Option<String>,
    pub ready: Option<bool>,
    pub on_blog: Option<bool>,
    pub on_news: Option<bool>,
    pub on_home: Option<bool>,
    pub products: Option<Vec<String>>,
    pub categories: Option<Vec<u32>>,
    pub primary_category: Option<u32>,
    pub image: Option<String>,
    pub image_alt: Option<String>,
    pub caption: Option<String>,
    pub link_mode: Option<String>,
    pub external_url: Option<String>,
    pub canonical: Option<String>,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
}

pub async fn store(Json(entry): Json<Entry>) -> laravel::Result<Json<Value>> {
    save(None, entry).await
}
pub async fn update(Params(id): Params<u32>, Json(entry): Json<Entry>) -> laravel::Result<Json<Value>> {
    save(Some(id), entry).await
}

pub async fn save(id: Option<u32>, entry: Entry) -> laravel::Result<Json<Value>> {
    admin_ui::authorize(if id.is_some() { "blog.edit" } else { "blog.create" })?;
    let channel = channel()?;
    let Entry {
        locale,
        slug,
        title,
        content,
        excerpt,
        revision,
        author,
        starts_on,
        ends_on,
        state,
        ready,
        on_blog,
        on_news,
        on_home,
        categories,
        primary_category,
        products,
        image,
        image_alt,
        caption,
        link_mode,
        external_url,
        canonical,
        meta_title,
        meta_description,
    } = entry;
    if slug.len() > 180
        || slug
            .split('-')
            .any(|s| s.is_empty() || !s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
        || title.trim().is_empty()
        || title.len() > 1024
        || content.len() > 500_000
    {
        return Err(laravel::abort(422));
    }
    if state
        .as_deref()
        .is_some_and(|s| !matches!(s, "draft" | "enabled" | "disabled"))
        || products.as_ref().is_some_and(|s| {
            s.len() > 100
                || s.iter().any(|v| v.trim().is_empty() || v.len() > 255)
                || s.iter().collect::<std::collections::HashSet<_>>().len() != s.len()
        })
    {
        return Err(laravel::abort(422));
    }
    if image.as_ref().is_some_and(|p| {
        !p.is_empty()
            && (!(p.starts_with('/') || p.starts_with("https://") || p.starts_with("http://"))
                || p.starts_with("//")
                || p.contains('\\')
                || p.chars().any(char::is_control))
    }) {
        return Err(laravel::abort(422));
    }
    let http_url = |value: &str| {
        value
            .parse::<laravel::axum::http::Uri>()
            .ok()
            .is_some_and(|url| matches!(url.scheme_str(), Some("http" | "https")) && url.host().is_some())
            && !value.contains('\\')
    };
    if link_mode
        .as_deref()
        .is_some_and(|m| !matches!(m, "article" | "static" | "external"))
        || canonical
            .as_deref()
            .is_some_and(|url| !url.is_empty() && !http_url(url))
        || external_url
            .as_deref()
            .is_some_and(|url| !url.is_empty() && !http_url(url))
        || (link_mode.as_deref() == Some("external") && !external_url.as_deref().is_some_and(http_url))
    {
        return Err(laravel::abort(422));
    }
    if content.to_ascii_lowercase().contains("data:image/") {
        return Err(laravel::abort(422));
    }
    let start = starts_on
        .as_deref()
        .map(str::parse::<laravel::time::civil::Date>)
        .transpose()
        .map_err(|_| laravel::abort(422))?;
    let end = ends_on
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(str::parse::<laravel::time::civil::Date>)
        .transpose()
        .map_err(|_| laravel::abort(422))?;
    if start.zip(end).is_some_and(|(s, e)| e <= s) {
        return Err(laravel::abort(422));
    }
    if state.is_some()
        || ready == Some(true)
        || on_home.is_some()
        || on_news.is_some()
        || on_blog.is_some()
        || ends_on.is_some()
        || starts_on.is_some()
    {
        admin_ui::authorize("blog.publish")?;
    }
    let config = laravel::config();
    let settings = config.section::<Bagisto>();
    let timezone = settings
        .blog_timezone
        .clone()
        .unwrap_or_else(|| settings.timezone.clone());
    let result=db::transaction(async |_|{
        let enabled=db::query!("SELECT EXISTS(SELECT 1 FROM channel_locales cl JOIN channels c ON c.id=cl.channel_id JOIN locales l ON l.id=cl.locale_id WHERE c.code={channel} AND l.code={locale})").scalar::<bool>().await?;
        if enabled!=Some(true){return Err(laravel::abort(422));}
        let valid_range=db::query!("SELECT COALESCE(CASE WHEN {ends_on}::text IS NULL THEN p.ends_on ELSE NULLIF({ends_on},'')::date END >
            COALESCE({starts_on}::text::date,p.starts_on,(now() AT TIME ZONE {timezone})::date),true)
            FROM (VALUES(1)) a(n) LEFT JOIN blog_posts p ON p.id={id} AND p.channel={channel}").scalar::<bool>().await?;
        if valid_range!=Some(true){return Err(laravel::abort(422));}
        let post_id=if let Some(id)=id{
            let previous=db::query!("SELECT state FROM blog_posts WHERE id={id} AND channel={channel} AND revision={revision} FOR UPDATE").scalar::<String>().await?.ok_or_else(||laravel::abort(409))?;
            if previous=="enabled"{admin_ui::authorize("blog.publish")?;}
            db::query!("UPDATE blog_posts SET author=COALESCE({author},author), starts_on=COALESCE({starts_on}::text::date,starts_on), ends_on=CASE WHEN {ends_on}::text IS NULL THEN ends_on ELSE NULLIF({ends_on},'')::date END,
            state=COALESCE({state},state),on_blog=COALESCE({on_blog},on_blog),on_home=COALESCE({on_home},on_home),on_news=COALESCE({on_news},on_news),revision=revision+1 WHERE id={id}").update().await?;
            id
        }else{
            db::query!("INSERT INTO blog_posts(channel,author,state,starts_on,ends_on,timezone,on_blog,on_news,on_home) VALUES({channel},COALESCE({author},''),COALESCE({state},'draft'),COALESCE({starts_on}::text::date,(now() AT TIME ZONE {timezone})::date),NULLIF({ends_on},'')::date,{timezone},COALESCE({on_blog},true),COALESCE({on_news},false),COALESCE({on_home},false)) RETURNING id").scalar::<u32>().await?.ok_or_else(||laravel::abort(500))?
        };
        let previous=db::query!("SELECT content FROM blog_post_translations WHERE post_id={post_id} AND locale={locale}").scalar::<String>().await?;
        let content=if previous.as_deref()==Some(content.as_str()){content}else{
            const SECTION: &str = "<!-- article-section -->";
            content.split(SECTION).map(purify::clean).collect::<Vec<_>>().join(SECTION)
        };
        db::query!("INSERT INTO blog_post_translations(channel,post_id,locale,title,content,excerpt,ready,image,meta_title,meta_description) VALUES({channel},{post_id},{locale},{title},{content},COALESCE({excerpt},''),COALESCE({ready},false),COALESCE({image},''),COALESCE({meta_title},''),COALESCE({meta_description},''))
        ON CONFLICT(channel,locale,post_id) DO UPDATE SET title=EXCLUDED.title,content=EXCLUDED.content,excerpt=COALESCE({excerpt},blog_post_translations.excerpt),ready=COALESCE({ready},blog_post_translations.ready),image=COALESCE({image},blog_post_translations.image),meta_title=COALESCE({meta_title},blog_post_translations.meta_title),meta_description=COALESCE({meta_description},blog_post_translations.meta_description)").insert().await?;
        db::query!("UPDATE blog_post_translations SET image_alt=COALESCE({image_alt},image_alt),caption=COALESCE({caption},caption),link_mode=COALESCE({link_mode},link_mode),external_url=COALESCE({external_url},external_url),canonical=COALESCE({canonical},canonical) WHERE post_id={post_id} AND locale={locale}").update().await?;
        db::query!("UPDATE blog_post_urls SET is_current=false WHERE post_id={post_id} AND locale={locale} AND is_current AND slug<>{slug}").update().await?;
        let owner=db::query!("INSERT INTO blog_post_urls(channel,locale,slug,post_id,is_current) VALUES({channel},{locale},{slug},{post_id},true) ON CONFLICT(channel,locale,slug) DO UPDATE SET is_current=true WHERE blog_post_urls.post_id=EXCLUDED.post_id RETURNING post_id").scalar::<u32>().await?;
        if owner.is_none(){return Err(laravel::abort(409));}
        if let Some(categories)=categories {
            if primary_category.is_some_and(|id|!categories.contains(&id)) || categories.iter().collect::<std::collections::HashSet<_>>().len()!=categories.len(){return Err(laravel::abort(422));}
            db::query!("DELETE FROM blog_post_categories WHERE post_id={post_id}").delete().await?;
            for category in categories{
                let primary=Some(category)==primary_category;
                let found=db::query!("INSERT INTO blog_post_categories(channel,post_id,category_id,is_primary) SELECT {channel},{post_id},id,{primary} FROM blog_categories WHERE channel={channel} AND id={category} RETURNING category_id").scalar::<u32>().await?;
                if found.is_none(){return Err(laravel::abort(422));}
            }
        }
        if let Some(skus)=products{
            let ordered = serde_json::to_string(&skus)?;
            let unchanged = db::query!("SELECT COALESCE(jsonb_agg(sku ORDER BY position), '[]'::jsonb) = {ordered}::text::jsonb FROM blog_post_products WHERE post_id={post_id}")
                .scalar::<bool>().await?;
            if unchanged == Some(true) { return Ok(post_id); }
            db::query!("DELETE FROM blog_post_products WHERE post_id={post_id}").delete().await?;
            for (position,sku) in skus.into_iter().enumerate(){let position=position as i32;
                db::query!("INSERT INTO blog_post_products(post_id,sku,position) VALUES({post_id},{sku},{position})").insert().await?;
            }
        }
        Ok(post_id)
    }).await?;
    crate::fpc::clear().await?;
    Ok(Json(json!({"id":result})))
}

#[laravel::input]
pub struct Revision {
    pub revision: u32,
}
pub async fn destroy(Params(id): Params<u32>, Json(input): Json<Revision>) -> laravel::Result<Json<Value>> {
    admin_ui::authorize("blog.delete")?;
    let channel = channel()?;
    let revision = input.revision;
    let deleted =
        db::query!("DELETE FROM blog_posts WHERE id={id} AND channel={channel} AND revision={revision} RETURNING id")
            .scalar::<u32>()
            .await?;
    if deleted.is_none() {
        return Err(laravel::abort(409));
    }
    crate::fpc::clear().await?;
    Ok(Json(json!({"id":id})))
}

#[laravel::input]
struct Preview {
    locale: String,
    products: Option<Vec<String>>,
    image: Option<String>,
    image_alt: Option<String>,
    caption: Option<String>,
    author: Option<String>,
    title: String,
    content: String,
    excerpt: Option<String>,
}
async fn preview(Json(p): Json<Preview>) -> laravel::Result<Response> {
    let admin = admin_ui::authorize("blog")?;
    if !(admin.can("blog.edit") || admin.can("blog.create")) {
        return Err(laravel::abort(403));
    }
    let channel = channel()?;
    super::check_locale(&channel, &p.locale).await?;
    let skus = p.products.unwrap_or_default();
    if skus.len() > 100 || p.content.len() > 500_000 {
        return Err(laravel::abort(422));
    }
    let products = super::article_products(&channel, &p.locale, None, &skus).await?;
    laravel::context::add_hidden("blog.storefront_preview", true);
    crate::support::translator::set_locale(&p.locale);
    let guest_cart = crate::checkout::cart::Cart::new(Default::default(), None);
    crate::support::views::cart::share_cart(&guest_cart).await?;
    crate::theme::sections::load_layout_sections().await?;
    Ok(crate::support::views::composed(
        "shop.blog.article",
        json!({"products":products,"post":{"author":p.author,"image":p.image,"image_alt":p.image_alt,"caption":p.caption,"title":p.title,"content":purify::clean(&p.content),"excerpt":p.excerpt}}),
    )
    .into_response()
    .with_header("cache-control", "private, no-store")
    .with_header("x-robots-tag", "noindex, nofollow"))
}

#[laravel::input]
struct Products {
    skus: Vec<String>,
}

async fn check_products(Json(input): Json<Products>) -> laravel::Result<Json<Value>> {
    admin_ui::authorize("blog")?;
    if input.skus.len() > 100 || input.skus.iter().any(|sku| sku.len() > 255) {
        return Err(laravel::abort(422));
    }
    let channel = channel()?;
    let skus = serde_json::to_string(&input.skus)?;
    let rows = db::query!(
        "SELECT s.sku FROM jsonb_array_elements_text({skus}::text::jsonb) WITH ORDINALITY AS s(sku,n)
        WHERE NOT EXISTS(SELECT 1 FROM products p JOIN product_channels pc ON pc.product_id=p.id
        JOIN channels c ON c.id=pc.channel_id WHERE c.code={channel} AND p.sku=s.sku) ORDER BY n"
    )
    .select()
    .await?;
    let missing = rows
        .into_iter()
        .map(|r| r.try_get::<String>("sku"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(Json(json!({"missing":missing})))
}

#[laravel::query]
struct CatalogSearch {
    query: String,
    locale: String,
}
async fn search_products(Query(input): Query<CatalogSearch>) -> laravel::Result<Json<Value>> {
    admin_ui::authorize("blog")?;
    let channel = channel()?;
    let locale = input.locale;
    let term = input.query.trim();
    if term.is_empty() || term.len() > 255 {
        return Ok(Json(json!({"data":[]})));
    }
    super::check_locale(&channel, &locale).await?;
    let rows = db::query!(
        "SELECT p.id,p.sku,COALESCE(f.name,p.sku) AS name,i.path FROM products p
        JOIN product_channels pc ON pc.product_id=p.id JOIN channels c ON c.id=pc.channel_id
        LEFT JOIN product_flat f ON f.product_id=p.id AND f.channel=c.code AND f.locale={locale}
        LEFT JOIN LATERAL(SELECT path FROM product_images WHERE product_id=p.id ORDER BY position,id LIMIT 1) i ON true
        WHERE c.code={channel} AND (p.id::text={term} OR p.sku ILIKE '%'||{term}||'%' OR f.name ILIKE '%'||{term}||'%')
        ORDER BY (p.id::text={term} OR p.sku={term}) DESC,name,p.id LIMIT 30"
    )
    .select()
    .await?;
    let items=rows.into_iter().map(|r|{
        let images=r.try_get::<Option<String>>("path")?.into_iter().map(|path|json!({"url":crate::support::storage::url(&path)})).collect::<Vec<_>>();
        Ok::<_,laravel::Error>(json!({"id":r.try_get::<u32>("id")?,"sku":r.try_get::<String>("sku")?,"name":r.try_get::<String>("name")?,"images":images,"inventories":[]}))
    }).collect::<laravel::Result<Vec<_>>>()?;
    Ok(Json(json!({"data":items})))
}
