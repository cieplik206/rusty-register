//! Port of `Webkul\Admin\Http\Controllers\CMS\PageController`.

use laravel::prelude::*;
use laravel::validation::{Field, Rule, RuleError, Rules, ValidatesRequest, ValidationRule};
use serde_json::{Map, Value, json};

use crate::admin::data_grids::cms::CMSPageDataGrid;
use crate::cms::events::{PageCreated, PageDeleting, PageUpdated, PageUpdating};
use crate::cms::pages;
use crate::http::handlers::admin::catalog::MassDestroyRequest;
use crate::http::handlers::admin::marketing::route_id;
use crate::http::handlers::admin::settings::{datagrid, message, request_only};
use crate::http::input::Submitted;
use crate::support::core;
use crate::support::core::clean_content::clean_content;
use crate::support::core::config::display;
use crate::support::core::rules::Slug;
use crate::support::routes;
use crate::support::translator::trans;

/// `store`'s `$this->validate(request(), [...])`.
#[laravel::input]
#[validate(anyone)]
pub struct StorePage {
    #[validate(required, max_length(255), unique("cms_page_translations", "url_key"), Slug)]
    url_key: Option<String>,
    #[validate(required, max_length(255))]
    page_title: Option<String>,
    #[validate(required)]
    html_content: Option<Value>,
    #[validate(required, min_items(1))]
    channels: Option<Vec<Value>>,
}

/// `update`'s closure rule on the URL key: no other page has it.
struct UrlKeyUnique(u32);

impl ValidationRule for UrlKeyUnique {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let url_key = match field.value.map(Submitted::of) {
            Some(Submitted::String(text)) => text.to_owned(),
            Some(Submitted::Number(number)) => number.to_string(),
            _ => return Ok(()),
        };

        if pages::is_url_key_unique(self.0, &url_key).await? {
            Ok(())
        } else {
            Err(field.reject(trans("admin::app.cms.index.already-taken", &[("name", "Page")])))
        }
    }
}

/// `update`'s `$this->validate(request(), [...])`, its rules keyed by the requested locale.
#[laravel::input]
pub struct UpdatePage {
    #[validate(required, min_items(1))]
    channels: Option<Vec<Value>>,
}

impl ValidatesRequest for UpdatePage {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let id = route_id(request).unwrap_or_default();
        let locale = core::current().requested_locale_code();

        Ok(rules
            .field(
                format!("{locale}.url_key"),
                (
                    Rule::required(),
                    Rule::max_length(255),
                    Rule::custom(Slug),
                    Rule::custom(UrlKeyUnique(id)),
                ),
            )
            .field(
                format!("{locale}.page_title"),
                (Rule::required(), Rule::max_length(255)),
            )
            .field(format!("{locale}.html_content"), [Rule::required()]))
    }
}

/// `admin.cms.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(CMSPageDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.cms.index", ()).into_response())
}

/// `admin.cms.create`.
pub async fn create() -> laravel::Result<Response> {
    Ok(crate::admin_ui::page("admin.cms.create", ()).into_response())
}

/// `admin.cms.store`.
pub async fn store(session: Session, Valid(_form): Valid<StorePage>) -> laravel::Result<Redirect> {
    let mut data = request_only(&[
        "page_title",
        "channels",
        "html_content",
        "meta_title",
        "url_key",
        "meta_keywords",
        "meta_description",
    ]);

    let html_content = data.get("html_content").map(display).unwrap_or_default();
    data["html_content"] = json!(clean_content(&html_content));

    let page = pages::create(&data).await?;

    PageCreated { page }.dispatch().await?;

    session.flash("success", trans("admin::app.cms.create-success", &[]));

    routes::redirect("admin.cms.index")
}

/// `admin.cms.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    Ok(crate::admin_ui::page("admin.cms.edit", json!({ "page": pages::view_data(id).await? })).into_response())
}

/// `admin.cms.update`: the requested locale's translation and the channels.
pub async fn update(
    session: Session,
    Params(id): Params<u32>,
    Valid(_form): Valid<UpdatePage>,
) -> laravel::Result<Redirect> {
    PageUpdating { page_id: id }.dispatch().await?;

    let core = core::current();
    let locale = core.requested_locale_code();
    let input = &core.request().input;

    let mut locale_data: Map<String, Value> = input
        .get(&locale)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let html_content = locale_data.get("html_content").map(display).unwrap_or_default();
    locale_data.insert("html_content".to_owned(), json!(clean_content(&html_content)));

    let mut data = Map::new();
    data.insert(locale.clone(), Value::Object(locale_data));
    data.insert(
        "channels".to_owned(),
        input.get("channels").cloned().unwrap_or(Value::Null),
    );
    data.insert("locale".to_owned(), json!(locale));

    let page = pages::update(&Value::Object(data), id).await?;

    PageUpdated { page }.dispatch().await?;

    session.flash("success", trans("admin::app.cms.update-success", &[]));

    routes::redirect("admin.cms.index")
}

/// Editors see the history and unpublished drafts for the selected language.
pub async fn versions(Params(id): Params<u32>) -> laravel::Result<Response> {
    crate::admin_ui::authorize("cms.edit")?;
    let core = core::load().await?;
    let locale = core.requested_locale_code();
    let page = crate::models::cms::Page::find_or_fail(id).await?;
    let translation = page
        .translations()
        .filter(crate::models::cms::PageTranslation::locale.eq(locale.as_str()))
        .first()
        .await?;
    Ok(crate::admin_ui::page("admin.cms.versions",json!({
        "pageId":id,"locale":locale,"locales":core.all_locales().iter().map(|l|json!({"code":l.code,"name":l.name})).collect::<Vec<_>>(),
        "versions":crate::cms::versions::history(id,&locale).await?,
        "live":translation.map(crate::cms::versions::Content::from)
    })).into_response())
}

pub async fn draft(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    crate::admin_ui::authorize("cms.edit")?;
    let core = core::load().await?;
    let input = &core.request().input;
    let locale = input
        .get("locale")
        .and_then(Value::as_str)
        .ok_or_else(|| laravel::abort(422))?;
    let content = serde_json::from_value(input.get("content").cloned().unwrap_or(Value::Null))
        .map_err(|_| laravel::abort(422))?;
    Ok(Json(json!(crate::cms::versions::draft(id, locale, content).await?)))
}

pub async fn publish(Params((id, version)): Params<(u32, u32)>) -> laravel::Result<Json<Value>> {
    crate::admin_ui::authorize("cms.edit")?;
    Ok(Json(json!(crate::cms::versions::publish(id, version).await?)))
}

/// `cms.page.delete.before`, then the delete.
async fn delete_page(id: u32) -> laravel::Result<()> {
    PageDeleting { page_id: id }.dispatch().await?;

    pages::delete(id).await
}

/// `admin.cms.delete`: a page that cannot be deleted answers "no resource", still with a `200`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    match delete_page(id).await {
        Ok(()) => Ok(message("admin::app.cms.delete-success")),
        Err(_) => Ok(message("admin::app.cms.no-resource")),
    }
}

/// `admin.cms.mass_delete`.
pub async fn mass_destroy(Valid(form): Valid<MassDestroyRequest>) -> laravel::Result<Json<Value>> {
    for id in form.indices {
        delete_page(id).await?;
    }

    Ok(message("admin::app.cms.index.datagrid.mass-delete-success"))
}
