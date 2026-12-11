use crate::admin_ui;
use laravel::{db, prelude::*};
use serde_json::{Value, json};

pub async fn index() -> laravel::Result<Json<Value>> {
    admin_ui::authorize("blog")?;
    let channel = super::channel()?;
    let rows=db::query!("SELECT to_jsonb(c)||jsonb_build_object('translations',(SELECT jsonb_object_agg(t.locale,to_jsonb(t)||jsonb_build_object('slug',u.slug)) FROM blog_category_translations t JOIN blog_category_urls u ON (u.category_id,u.locale)=(t.category_id,t.locale) AND u.is_current WHERE t.category_id=c.id)) AS item FROM blog_categories c WHERE channel={channel} ORDER BY admin_name,id").select().await?.into_iter().map(|r|r.try_get::<Value>("item")).collect::<std::result::Result<Vec<_>,_>>()?;
    Ok(Json(json!(rows)))
}
#[laravel::input]
pub struct Category {
    pub admin_name: String,
    pub name: String,
    pub slug: String,
    pub locale: String,
    pub description: Option<String>,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
    pub ready: Option<bool>,
    pub revision: Option<u32>,
}

pub async fn store(Json(c): Json<Category>) -> laravel::Result<Json<Value>> {
    save(None, c).await
}
pub async fn update(Params(id): Params<u32>, Json(c): Json<Category>) -> laravel::Result<Json<Value>> {
    save(Some(id), c).await
}

pub async fn save(id: Option<u32>, c: Category) -> laravel::Result<Json<Value>> {
    admin_ui::authorize("blog.categories")?;
    let channel = super::channel()?;
    let Category {
        admin_name,
        name,
        slug,
        locale,
        description,
        meta_title,
        meta_description,
        ready,
        revision,
    } = c;
    if name.trim().is_empty() || admin_name.trim().is_empty() || !super::valid_slug(&slug) {
        return Err(laravel::abort(422));
    }
    let id=db::transaction(async |_|{
        super::check_locale(&channel,&locale).await?;
        let id=if let Some(id)=id{
            db::query!("UPDATE blog_categories SET admin_name={admin_name},revision=revision+1 WHERE id={id} AND channel={channel} AND revision={revision} RETURNING id").scalar::<u32>().await?.ok_or_else(||laravel::abort(409))?
        }else{
            db::query!("INSERT INTO blog_categories(channel,admin_name) VALUES({channel},{admin_name}) RETURNING id").scalar::<u32>().await?.ok_or_else(||laravel::abort(500))?
        };
        db::query!("INSERT INTO blog_category_translations(channel,category_id,locale,name,description,meta_title,meta_description,ready) VALUES({channel},{id},{locale},{name},COALESCE({description},''),COALESCE({meta_title},''),COALESCE({meta_description},''),COALESCE({ready},false)) ON CONFLICT(channel,locale,category_id) DO UPDATE SET name=EXCLUDED.name,description=COALESCE({description},blog_category_translations.description),meta_title=COALESCE({meta_title},blog_category_translations.meta_title),meta_description=COALESCE({meta_description},blog_category_translations.meta_description),ready=COALESCE({ready},blog_category_translations.ready)").insert().await?;
        db::query!("UPDATE blog_category_urls SET is_current=false WHERE category_id={id} AND locale={locale} AND slug<>{slug} AND is_current").update().await?;
        let owner=db::query!("INSERT INTO blog_category_urls(channel,locale,slug,category_id,is_current) VALUES({channel},{locale},{slug},{id},true) ON CONFLICT(channel,locale,slug) DO UPDATE SET is_current=true WHERE blog_category_urls.category_id=EXCLUDED.category_id RETURNING category_id").scalar::<u32>().await?;
        if owner.is_none(){return Err(laravel::abort(409));}
        Ok(id)
    }).await?;
    crate::fpc::clear().await?;
    Ok(Json(json!({"id":id})))
}

pub async fn destroy(
    Params(id): Params<u32>,
    Json(input): Json<super::admin::Revision>,
) -> laravel::Result<Json<Value>> {
    admin_ui::authorize("blog.categories")?;
    let channel = super::channel()?;
    let revision = input.revision;
    if db::query!(
        "DELETE FROM blog_categories WHERE channel={channel} AND id={id} AND revision={revision} RETURNING id"
    )
    .scalar::<u32>()
    .await?
    .is_none()
    {
        return Err(laravel::abort(409));
    }
    crate::fpc::clear().await?;
    Ok(Json(json!({"id":id})))
}
