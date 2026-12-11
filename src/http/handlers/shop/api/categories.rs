//! `Webkul\Shop\Http\Controllers\API\CategoryController`: the storefront's categories, their
//! filterable attributes and the price range of their products.

use laravel::db::{self, col};
use laravel::pagination;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::super::{input, json_resource};
use super::products::{catalog_api_cache, with_catalog_cache_headers};
use crate::http::middleware::preview::without_preview_parameters;
use crate::models::attribute::{Attribute, AttributeOption, AttributeOptionTranslation, AttributeTranslation};
use crate::models::category::{Category, CategoryTranslation};
use crate::product::listing;
use crate::shop::resources::{category_resource, category_tree_resource, paginated_collection, translated};
use crate::support::core::{self, config::display};
use crate::support::{php, translator};

/// `urldecode($value)`.
fn urldecode(value: &str) -> String {
    php::rawurldecode(&value.replace('+', " "))
}

/// Port of `CategoryRepository::getAll`: the categories matching the parameters, a page of
/// `limit` (10 by default) at a time, by position.
async fn get_all(params: &Map<String, Value>) -> laravel::Result<Value> {
    let mut query = db::table("categories").select(["categories.id"]).left_join(
        "category_translations",
        col("category_translations.category_id").eq(col("categories.id")),
    );

    for (key, value) in params {
        let text = display(value);

        query = match key.as_str() {
            "name" => query.filter(col("category_translations.name").like(format!("%{}%", urldecode(&text)))),
            "description" => {
                query.filter(col("category_translations.description").like(format!("%{}%", urldecode(&text))))
            }
            "status" => query.filter(col("categories.status").eq(text)),
            "only_children" => query.filter(col("categories.parent_id").is_not_null()),
            "parent_id" => {
                let parent_ids: Vec<String> = text
                    .split(',')
                    .map(str::trim)
                    .filter(|id| !id.is_empty() && *id != "0")
                    .map(str::to_owned)
                    .collect();

                query.filter(col("categories.parent_id").is_in(parent_ids))
            }
            "locale" => query.filter(col("category_translations.locale").eq(text)),
            _ => query,
        };
    }

    let per_page = params
        .get("limit")
        .and_then(crate::product::data::to_number)
        .map_or(10, |limit| limit as i64);
    let per_page = u64::try_from(per_page).ok().filter(|limit| *limit > 0).unwrap_or(15);
    let page = pagination::current_page();

    let query = query.order_by("categories.position").order_by("categories.id");

    let total = db::table(db::sub(query.clone(), "aggregate_table")).count().await?;
    let ids: Vec<u32> = query.for_page(page, per_page).pluck("categories.id").await?;

    let found = Category::query().filter(Category::id.is_in(&ids)).get().await?;

    let mut resources = Vec::with_capacity(ids.len());
    for id in &ids {
        if let Some(category) = found.iter().find(|category| category.id == *id) {
            resources.push(Value::Object(category_resource(category).await?));
        }
    }

    paginated_collection(resources, total, per_page, page)
}

/// `shop.api.categories.index`: the enabled categories in the current locale, cached per catalog
/// version.
pub async fn index() -> laravel::Result<Response> {
    let mut params = Map::new();
    params.insert(String::from("status"), json!(1));
    params.insert(String::from("locale"), json!(translator::locale()));

    let all = match input() {
        Value::Object(all) => without_preview_parameters(all),
        _ => Map::new(),
    };
    params.extend(all.clone());

    let cache = catalog_api_cache().await?;

    let data: Value = cache
        .remember("categories", &Value::Object(all), || async { get_all(&params).await })
        .await?;

    Ok(with_catalog_cache_headers(&cache, data))
}

/// Port of `CategoryRepository::getVisibleCategoryTree($rootId)` as `CategoryTreeResource`s: the
/// enabled descendants of the root (or every enabled category), nested by parent, by position.
pub async fn visible_category_tree(root_id: Option<u32>) -> laravel::Result<Vec<Value>> {
    let mut query = Category::query().filter(Category::status.eq(true));

    if let Some(root_id) = root_id {
        let Some(root) = Category::find(root_id).await? else {
            return Ok(Vec::new());
        };

        query = query
            .filter(Category::_lft.ge(root._lft))
            .filter(Category::_lft.le(root._rgt));
    }

    let categories = query.order_by(Category::position).get().await?;
    let ids: Vec<u32> = categories.iter().map(|category| category.id).collect();
    let translations = CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.is_in(&ids))
        .order_by(CategoryTranslation::id)
        .get()
        .await?;

    // `toTree($root)`: the nodes whose parent is the root, or the nodes whose parent is not in
    // the set when no root is given.
    let is_top = |category: &Category| match root_id {
        Some(root_id) => category.parent_id == Some(root_id),
        None => category
            .parent_id
            .is_none_or(|parent_id| !categories.iter().any(|other| other.id == parent_id)),
    };

    fn node(category: &Category, categories: &[Category], translations: &[CategoryTranslation]) -> Value {
        let children = categories
            .iter()
            .filter(|child| child.parent_id == Some(category.id))
            .map(|child| node(child, categories, translations))
            .collect();

        let own: Vec<CategoryTranslation> = translations
            .iter()
            .filter(|translation| translation.category_id == category.id)
            .cloned()
            .collect();

        category_tree_resource(category, &own, children)
    }

    Ok(categories
        .iter()
        .filter(|category| is_top(category))
        .map(|category| node(category, &categories, &translations))
        .collect())
}

/// `shop.api.categories.tree`: the visible tree under the current channel's root category.
pub async fn tree() -> laravel::Result<Response> {
    let root_id = core::load()
        .await?
        .current_channel()
        .and_then(|channel| channel.root_category_id);

    Ok(json_resource(json!(visible_category_tree(root_id).await?)))
}

/// `AttributeResource`: the attribute with its name in the current locale, else its admin name.
async fn attribute_resources(attributes: &[Attribute]) -> laravel::Result<Value> {
    let ids: Vec<u32> = attributes.iter().map(|attribute| attribute.id).collect();
    let translations = AttributeTranslation::query()
        .filter(AttributeTranslation::attribute_id.is_in(&ids))
        .get()
        .await?;

    Ok(json!(
        attributes
            .iter()
            .map(|attribute| {
                let own: Vec<&AttributeTranslation> = translations
                    .iter()
                    .filter(|translation| translation.attribute_id == attribute.id)
                    .collect();
                let name = translated(
                    &own,
                    |translation| translation.locale.as_str(),
                    |translation| translation.name.clone(),
                );

                json!({
                    "id": attribute.id,
                    "code": attribute.code,
                    "type": attribute.r#type,
                    "name": name.unwrap_or_else(|| attribute.admin_name.clone()),
                })
            })
            .collect::<Vec<_>>()
    ))
}

/// `AttributeRepository::getFilterableAttributes`.
async fn filterable_attributes() -> laravel::Result<Vec<Attribute>> {
    Attribute::query()
        .filter(Attribute::is_filterable.eq(true))
        .order_by(Attribute::id)
        .get()
        .await
}

/// `shop.api.categories.attributes`: the category's filterable attributes, else every filterable
/// attribute.
pub async fn attributes() -> laravel::Result<Response> {
    let category_id = input().get("category_id").map(display).unwrap_or_default();

    if category_id.is_empty() || category_id == "0" {
        return Ok(json_resource(
            attribute_resources(&filterable_attributes().await?).await?,
        ));
    }

    let category = match category_id.parse::<u32>() {
        Ok(id) => Category::find(id).await?,
        Err(_) => None,
    }
    .ok_or_else(|| laravel::abort(404))?;

    let mut attributes = category.filterable_attributes().await?;

    if attributes.is_empty() {
        attributes = filterable_attributes().await?;
    }

    Ok(json_resource(attribute_resources(&attributes).await?))
}

/// `shop.api.categories.attribute_options`: a page of the attribute's options, by sort order,
/// matching the `search` in their label or admin name.
pub async fn attribute_options(Params(attribute_id): Params<u32>) -> laravel::Result<Response> {
    let attribute = Attribute::find(attribute_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    if attribute.r#type == "boolean" {
        return Ok(Json(json!({
            "data": [
                { "id": 0, "name": translator::trans("attribute::app.boolean.options.no", &[]) },
                { "id": 1, "name": translator::trans("attribute::app.boolean.options.yes", &[]) },
            ],
        }))
        .into_response());
    }

    let locale = core::load()
        .await?
        .current_locale()
        .map(|locale| locale.code.clone())
        .unwrap_or_default();

    let mut query = db::table("attribute_options")
        .select(["attribute_options.id"])
        .filter(col("attribute_options.attribute_id").eq(attribute.id));

    let search = input().get("search").map(display).unwrap_or_default();

    if !search.is_empty() && search != "0" {
        let pattern = format!("%{search}%");
        let labelled = db::table("attribute_option_translations")
            .select(["attribute_option_id"])
            .filter(col("locale").eq(locale.clone()))
            .filter(col("label").like(pattern.clone()));

        query = query.filter(col("attribute_options.id").is_in(labelled) | col("admin_name").like(pattern));
    }

    let per_page = 15;
    let page = pagination::current_page();
    let query = query.order_by("attribute_options.sort_order");

    let total = db::table(db::sub(query.clone(), "aggregate_table")).count().await?;
    let ids: Vec<u32> = query.for_page(page, per_page).pluck("attribute_options.id").await?;

    let options = AttributeOption::query()
        .filter(AttributeOption::id.is_in(&ids))
        .get()
        .await?;
    let translations = AttributeOptionTranslation::query()
        .filter(AttributeOptionTranslation::attribute_option_id.is_in(&ids))
        .get()
        .await?;

    let resources = ids
        .iter()
        .filter_map(|id| options.iter().find(|option| option.id == *id))
        .map(|option| {
            let own: Vec<&AttributeOptionTranslation> = translations
                .iter()
                .filter(|translation| translation.attribute_option_id == option.id)
                .collect();
            let label = translated(
                &own,
                |translation| translation.locale.as_str(),
                |translation| translation.label.clone(),
            );

            json!({
                "id": option.id,
                "name": label.or_else(|| option.admin_name.clone()),
            })
        })
        .collect();

    Ok(Json(paginated_collection(resources, total, per_page, page)?).into_response())
}

/// `shop.api.categories.max_price`: the highest price of the category's products, converted.
pub async fn max_price(Params(id): Params<Option<u32>>) -> laravel::Result<Response> {
    let mut params = Map::new();
    params.insert(String::from("category_id"), json!(id));
    params.insert(
        String::from("attribute_code"),
        input().get("attribute_code").cloned().unwrap_or_else(|| json!("price")),
    );

    let max_price = listing::max_price(&params).await?;
    let converted = core::load().await?.convert_price(max_price, None).await?;

    Ok(json_resource(json!({ "max_price": converted })))
}
