//! Port of `packages/Webkul/Category/src/Repositories/CategoryRepository.php`, with the parts of
//! `kalnoy/nestedset`'s `NodeTrait` (moves, subtree deletes, trees) and of the translatable
//! `Category` model the repository relies on.

use laravel::db::{self, Values, col};
use laravel::http::UploadedFile;
use laravel::storage;
use serde_json::{Map, Value, json};

use crate::models::category::{Category, CategoryTranslation};
use crate::support::core::config::{display, is_truthy};
use crate::support::core::repositories::fill;
use crate::support::core::{self, media_file_name, site_url};
use crate::support::translator;

/// `Category::$translatedAttributes`.
pub const TRANSLATED_ATTRIBUTES: [&str; 8] = [
    "name",
    "description",
    "slug",
    "meta_title",
    "meta_description",
    "meta_keywords",
    "logo_alt",
    "banner_alt",
];

/// The translated attributes, and the `locale_id` a translation row is filled with when the data
/// is copied to every locale.
const TRANSLATION_FILLABLE: [&str; 9] = [
    "name",
    "description",
    "slug",
    "meta_title",
    "meta_description",
    "meta_keywords",
    "logo_alt",
    "banner_alt",
    "locale_id",
];

/// The uploads of a category form, by input name (`logo_path.image_0`).
pub type Uploads = [(String, UploadedFile)];

/// Port of `CategoryRepository::create`: the category placed in the tree, its translations, its
/// logo and banner, and its filterable attributes.
pub async fn create(mut data: Value, uploads: &Uploads) -> laravel::Result<Category> {
    if data["locale"] == "all" {
        let core = core::load().await?;

        for locale in core.all_locales() {
            for attribute in TRANSLATED_ATTRIBUTES {
                if let Some(value) = data.get(attribute).filter(|value| !value.is_null()).cloned() {
                    data[locale.code.as_str()][attribute] = value;
                    data[locale.code.as_str()]["locale_id"] = json!(locale.id);
                }
            }
        }
    }

    let mut category = laravel::model::create!(Category {
        position: fill::integer(&data["position"])
            .and_then(|position| i32::try_from(position).ok())
            .unwrap_or_default(),
        status: is_truthy(&data["status"]),
        display_mode: data["display_mode"].as_str().map(str::to_owned),
        parent_id: parent_id(&data["parent_id"]),
        additional: data
            .get("additional")
            .filter(|additional| !additional.is_null())
            .cloned(),
    })
    .await?;

    fill::fill_translations(
        "category_translations",
        "category_id",
        u64::from(category.id),
        &data,
        &TRANSLATION_FILLABLE,
        false,
    )
    .await?;

    upload_images(&data, &mut category, "logo_path", uploads).await?;

    upload_images(&data, &mut category, "banner_path", uploads).await?;

    if data.get("attributes").is_some_and(|attributes| !attributes.is_null()) {
        sync_filterable_attributes(category.id, &data["attributes"]).await?;
    }

    Category::find_or_fail(category.id).await
}

/// Port of `CategoryRepository::update`.
pub async fn update(data: Value, id: u32, uploads: &Uploads) -> laravel::Result<Category> {
    let mut category = Category::find_or_fail(id).await?;

    let data = same_slug_in_requested_locale(data).await?;

    if let Some(value) = data.get("parent_id") {
        let parent_id = parent_id(value);

        if parent_id != category.parent_id {
            append_to(&category, parent_id).await?;
            category.parent_id = parent_id;
        }
    }

    if let Some(position) = data.get("position") {
        category.position = fill::integer(position)
            .and_then(|position| i32::try_from(position).ok())
            .unwrap_or_default();
    }

    if let Some(status) = data.get("status") {
        category.status = is_truthy(status);
    }

    if let Some(display_mode) = data.get("display_mode") {
        category.display_mode = display_mode.as_str().map(str::to_owned);
    }

    if let Some(additional) = data.get("additional") {
        category.additional = (!additional.is_null()).then(|| additional.clone());
    }

    category.save().await?;

    fill::fill_translations(
        "category_translations",
        "category_id",
        u64::from(category.id),
        &data,
        &TRANSLATION_FILLABLE,
        false,
    )
    .await?;

    upload_images(&data, &mut category, "logo_path", uploads).await?;

    upload_images(&data, &mut category, "banner_path", uploads).await?;

    if data.get("attributes").is_some_and(|attributes| !attributes.is_null()) {
        sync_filterable_attributes(category.id, &data["attributes"]).await?;
    }

    Category::find_or_fail(category.id).await
}

/// `$category->delete()`: the category, then (`NodeTrait::deleteDescendants`) its subtree, the
/// gap it leaves closed, and (`CategoryObserver::deleted`) its media directory.
pub async fn delete(id: u32) -> laravel::Result<()> {
    let category = Category::find_or_fail(id).await?;
    let (lft, rgt) = (i64::from(category._lft), i64::from(category._rgt));

    category.delete().await?;

    db::table("categories")
        .filter(col("_lft").gt(lft))
        .filter(col("_lft").lt(rgt))
        .delete()
        .await?;

    let height = rgt - lft + 1;
    let cut = rgt + 1;

    db::table("categories")
        .filter(col("_lft").ge(cut) | col("_rgt").ge(cut))
        .update(
            Values::new()
                .set(
                    "_lft",
                    db::raw!("case when _lft >= {cut} then _lft - {height} else _lft end"),
                )
                .set(
                    "_rgt",
                    db::raw!("case when _rgt >= {cut} then _rgt - {height} else _rgt end"),
                ),
        )
        .await?;

    storage::delete_directory(&format!("categories/{id}")).await?;

    Ok(())
}

/// `$category->filterableAttributes()->sync($ids)`.
async fn sync_filterable_attributes(category_id: u32, ids: &Value) -> laravel::Result<()> {
    fill::sync(
        "category_filterable_attributes",
        "category_id",
        u64::from(category_id),
        "attribute_id",
        ids,
    )
    .await
}

/// A posted `parent_id`, `None` for a root.
fn parent_id(value: &Value) -> Option<u32> {
    fill::integer(value)
        .and_then(|id| u32::try_from(id).ok())
        .filter(|id| *id != 0)
}

/// `NodeTrait::appendToNode($parent)`, or `makeRoot()` without a parent, for a stored category:
/// the subtree moves to the end of the parent's children, or after the last tree.
async fn append_to(category: &Category, parent_id: Option<u32>) -> laravel::Result<()> {
    let position = match parent_id {
        Some(parent_id) => {
            let parent = Category::find_or_fail(parent_id).await?;

            if parent._lft >= category._lft && parent._lft <= category._rgt {
                return Err(laravel::Error::msg("Node must not be a descendant."));
            }

            i64::from(parent._rgt)
        }
        None => i64::from(Category::query().max(Category::_rgt).await?.unwrap_or(0)) + 1,
    };

    move_node(category.id, position).await
}

/// `QueryBuilder::moveNode($id, $position)`: shifts the node's subtree so it starts at
/// `position`, and the nodes in between to make room.
async fn move_node(id: u32, position: i64) -> laravel::Result<()> {
    let node = Category::find_or_fail(id).await?;
    let (lft, rgt) = (i64::from(node._lft), i64::from(node._rgt));

    if lft < position && position <= rgt {
        return Err(laravel::Error::msg("Cannot move node into itself."));
    }

    let from = lft.min(position);
    let to = rgt.max(position - 1);
    let mut height = rgt - lft + 1;
    let mut distance = to - from + 1 - height;

    if distance == 0 {
        return Ok(());
    }

    if lft > position {
        height = -height;
    } else {
        distance = -distance;
    }

    db::table("categories")
        .filter(col("_lft").between(from, to) | col("_rgt").between(from, to))
        .update(
            Values::new()
                .set(
                    "_lft",
                    db::raw!(
                        "case when _lft between {lft} and {rgt} then _lft + {distance} when _lft between {from} and {to} then _lft + {height} else _lft end"
                    ),
                )
                .set(
                    "_rgt",
                    db::raw!(
                        "case when _rgt between {lft} and {rgt} then _rgt + {distance} when _rgt between {from} and {to} then _rgt + {height} else _rgt end"
                    ),
                ),
        )
        .await?;

    Ok(())
}

/// `setSameAttributeValueToAllLocale($data, 'slug')`: the requested locale's slug, else the slug
/// of the locale the form names.
async fn same_slug_in_requested_locale(mut data: Value) -> laravel::Result<Value> {
    let core = core::load().await?;
    let requested = core.requested_locale_code();

    if core.all_locales().iter().any(|locale| locale.code == requested) {
        let slug = match &data[requested.as_str()]["slug"] {
            Value::Null => data[display(&data["locale"]).as_str()]["slug"].clone(),
            slug => slug.clone(),
        };

        data[requested.as_str()]["slug"] = slug;
    }

    Ok(data)
}

/// `$category->logo_path` or `->banner_path`.
fn image_path<'a>(category: &'a mut Category, kind: &str) -> &'a mut Option<String> {
    if kind == "banner_path" {
        &mut category.banner_path
    } else {
        &mut category.logo_path
    }
}

/// Port of `CategoryRepository::uploadImages`: a new upload replaces the stored image (as WebP,
/// named after the requested file name); a kept image is renamed to the requested name; no image
/// at all clears the stored one and its alt text. The alt text the form sends is saved in the
/// requested locales.
async fn upload_images(data: &Value, category: &mut Category, kind: &str, uploads: &Uploads) -> laravel::Result<()> {
    let prefix = kind.split("_path").next().unwrap_or(kind);

    let meta = match &data[format!("{prefix}_meta").as_str()] {
        Value::Object(meta) => meta.values().next().cloned(),
        Value::Array(meta) => meta.first().cloned(),
        _ => None,
    }
    .filter(|meta| !meta.is_null())
    .unwrap_or_else(|| json!({}));

    let file_name = meta["file_name"].as_str().map(str::to_owned);

    let file_prefix = format!("{kind}.");
    let files: Vec<(&str, &UploadedFile)> = uploads
        .iter()
        .filter_map(|(name, file)| name.strip_prefix(&file_prefix).map(|key| (key, file)))
        .collect();

    let given = data.get(kind).filter(|given| !given.is_null());

    if given.is_none() && files.is_empty() {
        if let Some(path) = image_path(category, kind).take() {
            storage::delete(&path).await?;
        }

        category.save().await?;

        clear_media_alt_text(category.id, &format!("{prefix}_alt")).await?;

        return Ok(());
    }

    let mut keys: Vec<String> = match given {
        Some(Value::Object(images)) => images.keys().cloned().collect(),
        Some(Value::Array(images)) => (0..images.len()).map(|index| index.to_string()).collect(),
        Some(_) => vec![String::new()],
        None => Vec::new(),
    };

    for (key, _) in &files {
        if !keys.iter().any(|existing| existing == key) {
            keys.push((*key).to_owned());
        }
    }

    for key in keys {
        if let Some((_, file)) = files.iter().find(|(name, _)| *name == key) {
            if let Some(path) = image_path(category, kind).as_deref() {
                storage::delete(path).await?;
            }

            let encoded = to_webp(file).await?;

            let path =
                media_file_name::resolve(&format!("categories/{}", category.id), file_name.as_deref(), "webp").await?;

            storage::put(&path, encoded).await?;
            crate::image_cache::controller::prepare(&path).await?;

            *image_path(category, kind) = Some(path);

            category.save().await?;
        } else if let Some(current) = image_path(category, kind).clone() {
            let renamed = media_file_name::rename_image(&current, file_name.as_deref()).await?;

            if renamed != current {
                *image_path(category, kind) = Some(renamed);

                category.save().await?;
            }
        }
    }

    if let Some(alt_text) = meta.get("alt_text") {
        save_media_alt_text(category.id, &format!("{prefix}_alt"), alt_text).await?;
    }

    Ok(())
}

/// `image_manager()->fromUpload($file)->toWebp()->toBytes()`.
async fn to_webp(file: &UploadedFile) -> laravel::Result<Vec<u8>> {
    crate::image_cache::to_webp(&file.bytes().await?)
}

/// `saveMediaAltText`: the alt text, in each requested locale the category has a translation in.
async fn save_media_alt_text(category_id: u32, attribute: &str, alt_text: &Value) -> laravel::Result<()> {
    for locale in core::load().await?.requested_locale_codes() {
        db::table("category_translations")
            .filter(col("category_id").eq(category_id))
            .filter(col("locale").eq(locale.as_str()))
            .update(fill::set(Values::new(), attribute, alt_text))
            .await?;
    }

    Ok(())
}

/// `clearMediaAltText`: the alt text, gone from every translation.
async fn clear_media_alt_text(category_id: u32, attribute: &str) -> laravel::Result<()> {
    db::table("category_translations")
        .filter(col("category_id").eq(category_id))
        .update(Values::new().set(attribute, None::<String>))
        .await?;

    Ok(())
}

/// The locales a category is read in: `Translatable::locale()`, the fallback
/// (`getFallbackLocale`, the default channel's default locale) and the current locale its `url`
/// is in.
struct Locales {
    translatable: String,
    fallback: Option<String>,
    current: String,
}

impl Locales {
    async fn load() -> laravel::Result<Self> {
        let core = core::load().await?;

        Ok(Self {
            translatable: translator::locale(),
            fallback: core
                .default_channel()
                .and_then(|channel| core.channel_default_locale(channel))
                .map(|locale| locale.code.clone()),
            current: core
                .current_locale()
                .map_or_else(translator::locale, |locale| locale.code.clone()),
        })
    }
}

/// The translations of the categories, by category.
async fn translations_of(ids: &[u32]) -> laravel::Result<Vec<CategoryTranslation>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.is_in(ids))
        .order_by(CategoryTranslation::id)
        .get()
        .await
}

/// `$category->toArray()`: its columns, `logo_url`, `banner_url` and `url`, its translated
/// attributes in the current locale (else the fallback locale), and its `translations`.
fn to_json(category: &Category, translations: &[&CategoryTranslation], locales: &Locales) -> laravel::Result<Value> {
    let mut json = serde_json::to_value(category)?;
    json.as_object_mut().map(|json| json.remove("translations"));

    let rows: Vec<Map<String, Value>> = translations
        .iter()
        .map(|translation| match serde_json::to_value(translation) {
            Ok(Value::Object(row)) => row,
            _ => Map::new(),
        })
        .collect();

    let translation = |locale: &str| {
        rows.iter()
            .find(|row| row.get("locale").and_then(Value::as_str) == Some(locale))
    };

    json["logo_url"] = category
        .logo_path
        .as_deref()
        .map_or(Value::Null, |path| json!(crate::support::storage::url(path)));
    json["banner_url"] = category
        .banner_path
        .as_deref()
        .map_or(Value::Null, |path| json!(crate::support::storage::url(path)));

    let slug = translation(&locales.current)
        .or_else(|| locales.fallback.as_deref().and_then(translation))
        .map(|row| display(&row["slug"]))
        .unwrap_or_default();
    json["url"] = json!(site_url(&slug));

    let current = translation(&locales.translatable);
    let fallback = locales.fallback.as_deref().and_then(translation);

    for attribute in TRANSLATED_ATTRIBUTES {
        let value = current
            .and_then(|row| row.get(attribute))
            .filter(|value| !value.is_null() && *value != "")
            .or_else(|| fallback.and_then(|row| row.get(attribute)))
            .cloned()
            .unwrap_or(Value::Null);

        json[attribute] = value;
    }

    json["translations"] = Value::Array(rows.into_iter().map(Value::Object).collect());

    Ok(json)
}

/// `$category->toArray()` of one category.
pub async fn category_json(category: &Category) -> laravel::Result<Value> {
    let locales = Locales::load().await?;
    let translations = translations_of(&[category.id]).await?;

    to_json(category, &translations.iter().collect::<Vec<_>>(), &locales)
}

/// The categories' `toArray()`, in order.
pub async fn categories_json(categories: &[Category]) -> laravel::Result<Vec<Value>> {
    let locales = Locales::load().await?;
    let ids: Vec<u32> = categories.iter().map(|category| category.id).collect();
    let translations = translations_of(&ids).await?;

    categories
        .iter()
        .map(|category| {
            let own: Vec<&CategoryTranslation> = translations
                .iter()
                .filter(|translation| translation.category_id == category.id)
                .collect();

            to_json(category, &own, &locales)
        })
        .collect()
}

/// Port of `CategoryRepository::getCategoryPaths($locale)`: every category below a root, by id in
/// tree order, read as the chain of its ancestors' names (`Category::PATH_SEPARATOR`), named in the
/// locale when it has a translation there.
pub async fn category_paths(locale: Option<&str>) -> laravel::Result<Vec<(u32, String)>> {
    let categories = Category::query()
        .order_by(Category::position)
        .order_by(Category::id)
        .get()
        .await?;

    let ids: Vec<u32> = categories.iter().map(|category| category.id).collect();
    let translations = translations_of(&ids).await?;
    let locales = Locales::load().await?;

    let translation = |category_id: u32, locale: &str| {
        translations
            .iter()
            .find(|translation| translation.category_id == category_id && translation.locale == locale)
    };

    // `$category->translate($locale)?->name ?? $category->name`.
    let name = |category: &Category| -> String {
        if let Some(translation) = locale.and_then(|locale| translation(category.id, locale)) {
            return translation.name.clone();
        }

        translation(category.id, &locales.translatable)
            .filter(|translation| !translation.name.is_empty())
            .or_else(|| {
                locales
                    .fallback
                    .as_deref()
                    .and_then(|fallback| translation(category.id, fallback))
            })
            .map(|translation| translation.name.clone())
            .unwrap_or_default()
    };

    // `readPathsUnder($levels, $parentId, $trail)`, depth first.
    fn read_paths_under(
        categories: &[Category],
        name: &dyn Fn(&Category) -> String,
        parent_id: u32,
        trail: &[String],
        paths: &mut Vec<(u32, String)>,
    ) {
        for category in categories
            .iter()
            .filter(|category| category.parent_id.unwrap_or(0) == parent_id)
        {
            let mut branch = trail.to_vec();

            if parent_id != 0 {
                branch.push(name(category));

                if !paths.iter().any(|(id, _)| *id == category.id) {
                    paths.push((category.id, branch.join(Category::PATH_SEPARATOR)));
                }
            }

            read_paths_under(categories, name, category.id, &branch, paths);
        }
    }

    let mut paths = Vec::new();

    read_paths_under(&categories, &name, 0, &[], &mut paths);

    Ok(paths)
}

/// `Collection::toTree($root)`: the categories whose parent is `root`, each with its `children`
/// among the given categories.
async fn to_tree(categories: &[Category], root: Option<u32>) -> laravel::Result<Vec<Value>> {
    let nodes = categories_json(categories).await?;

    fn children(categories: &[Category], nodes: &[Value], parent: Option<u32>) -> Vec<Value> {
        categories
            .iter()
            .zip(nodes)
            .filter(|(category, _)| category.parent_id == parent)
            .map(|(category, node)| {
                let mut node = node.clone();
                node["children"] = Value::Array(children(categories, nodes, Some(category.id)));
                node
            })
            .collect()
    }

    Ok(children(categories, &nodes, root))
}

/// Port of `CategoryRepository::getCategoryTree($id)`: every category (but `id`) as a tree, in
/// position order.
pub async fn category_tree(id: Option<u32>) -> laravel::Result<Vec<Value>> {
    let mut query = Category::query().order_by(Category::position);

    if let Some(id) = id {
        query = query.filter(Category::id.ne(id));
    }

    to_tree(&query.get().await?, None).await
}

/// Port of `CategoryRepository::getCategoryTreeWithoutDescendant($id)`: the tree without the
/// category and its subtree, which it cannot be moved under.
pub async fn category_tree_without_descendant(id: Option<u32>) -> laravel::Result<Vec<Value>> {
    let Some(id) = id else {
        return category_tree(None).await;
    };

    let node = Category::find_or_fail(id).await?;

    let categories = Category::query()
        .order_by(Category::position)
        .filter(Category::id.ne(id))
        .filter(!Category::_lft.between(node._lft + 1, node._rgt))
        .get()
        .await?;

    to_tree(&categories, None).await
}

/// Port of `CategoryRepository::getVisibleCategoryTree($id)`: the active categories under `id`
/// as a tree, or every active category's.
pub async fn visible_category_tree(id: Option<u32>) -> laravel::Result<Vec<Value>> {
    let query = Category::query()
        .order_by(Category::position)
        .filter(Category::status.eq(true));

    match id {
        Some(id) => {
            let node = Category::find_or_fail(id).await?;

            let categories = query.filter(Category::_lft.between(node._lft, node._rgt)).get().await?;

            to_tree(&categories, Some(id)).await
        }
        None => to_tree(&query.get().await?, None).await,
    }
}

/// Port of `CategoryRepository::getAll($params)`: a page of categories matching the filters, as
/// `LengthAwarePaginator::toArray()`.
pub async fn get_all(params: &Map<String, Value>) -> laravel::Result<Value> {
    let mut query = db::table("categories").select(["categories.*"]).left_join(
        "category_translations",
        col("category_translations.category_id").eq(col("categories.id")),
    );

    for (key, value) in params {
        query = match key.as_str() {
            "name" => query.filter(
                col("category_translations.name")
                    .like(format!("%{}%", crate::support::routes::urldecode(&display(value)))),
            ),
            "description" => query.filter(
                col("category_translations.description")
                    .like(format!("%{}%", crate::support::routes::urldecode(&display(value)))),
            ),
            "status" => query.filter(col("categories.status").eq(display(value))),
            "only_children" => query.filter(col("categories.parent_id").is_not_null()),
            "parent_id" => {
                let parent_ids: Vec<String> = display(value)
                    .split(',')
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned)
                    .collect();

                query.filter(col("categories.parent_id").is_in(parent_ids))
            }
            "locale" => query.filter(col("category_translations.locale").eq(display(value))),
            _ => query,
        };
    }

    let limit = params
        .get("limit")
        .and_then(fill::integer)
        .and_then(|limit| u64::try_from(limit).ok())
        .unwrap_or(10);

    let page = query
        .order_by("categories.position")
        .order_by("categories.id")
        .paginate::<Category>(limit)
        .await?;

    let data = categories_json(page.items()).await?;

    let mut json = serde_json::to_value(&page)?;
    json["data"] = Value::Array(data);

    Ok(json)
}
