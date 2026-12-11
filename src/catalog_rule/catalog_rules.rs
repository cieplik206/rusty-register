//! Port of `packages/Webkul/CatalogRule/src/Repositories/CatalogRuleRepository.php`, with the
//! condition attribute builders it shares with `CartRuleRepository`.

use laravel::db::{self, Values, col};
use serde_json::{Map, Value, json};

use crate::data_grid::GridRow;
use crate::models::catalog_rule::CatalogRule;
use crate::support::core::repositories::fill;
use crate::support::core::repositories::{RepositoryEntityCreated, RepositoryEntityUpdated};
use crate::support::translator::{self, trans};

const REPOSITORY: &str = "Webkul\\CatalogRule\\Repositories\\CatalogRuleRepository";

/// `CatalogRule::$fillable`.
const FILLABLE: [&str; 11] = [
    "name",
    "description",
    "starts_from",
    "ends_till",
    "status",
    "condition_type",
    "conditions",
    "end_other_rules",
    "action_type",
    "discount_amount",
    "sort_order",
];

/// PHP's `filter_var($value, FILTER_VALIDATE_BOOLEAN)`.
pub fn filter_bool(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() == Some(1.0),
        Value::String(text) => matches!(text.trim().to_lowercase().as_str(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}

/// `$value !== '' && $value !== null`.
pub fn is_given(value: &Value) -> bool {
    !matches!(value, Value::Null) && value.as_str() != Some("")
}

/// PHP's `(int) $value`.
pub fn php_int(value: &Value) -> i64 {
    match value {
        Value::Bool(flag) => i64::from(*flag),
        Value::Number(number) => number
            .as_i64()
            .unwrap_or_else(|| number.as_f64().unwrap_or_default() as i64),
        Value::String(text) => {
            let text = text.trim_start();
            let end = text
                .char_indices()
                .find(|&(index, character)| {
                    !(character.is_ascii_digit() || (index == 0 && matches!(character, '-' | '+')))
                })
                .map_or(text.len(), |(index, _)| index);

            text[..end].parse().unwrap_or_default()
        }
        _ => 0,
    }
}

/// `fill($data)` of a catalog rule through its mutators (`setStatusAttribute` and the rest).
fn values(data: &Value) -> Values {
    FILLABLE
        .iter()
        .filter_map(|column| Some((*column, data.get(column)?)))
        .fold(Values::new(), |values, (column, value)| match column {
            "status" | "end_other_rules" => values.set(column, filter_bool(value)),
            "starts_from" | "ends_till" if !is_given(value) => values.set(column, None::<String>),
            "discount_amount" if !is_given(value) => values.set(column, 0),
            "sort_order" => values.set(column, if is_given(value) { php_int(value) } else { 0 }),
            _ => fill::set(values, column, value),
        })
}

/// The ids a request lists under `key`.
pub fn ids(data: &Value, key: &str) -> Vec<u32> {
    data.get(key)
        .and_then(Value::as_array)
        .map(|ids| {
            ids.iter()
                .filter_map(|id| match id {
                    Value::Number(number) => number.as_u64(),
                    Value::String(text) => text.trim().parse().ok(),
                    _ => None,
                })
                .filter_map(|id| u32::try_from(id).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// `transformFormData($data)`: the conditions default to none.
fn transform_form_data(data: &Value) -> Value {
    let mut data = data.clone();

    if let Value::Object(map) = &mut data
        && map.get("conditions").is_none_or(Value::is_null)
    {
        map.insert("conditions".to_owned(), json!([]));
    }

    data
}

/// Port of `CatalogRuleRepository::create`: the rule with its channels and customer groups.
pub async fn create(data: &Value) -> laravel::Result<CatalogRule> {
    let data = transform_form_data(data);

    let id = db::table("catalog_rules")
        .insert_get_id(
            values(&data)
                .set("created_at", laravel::now())
                .set("updated_at", laravel::now()),
            "id",
        )
        .await?;
    let id = u32::try_from(id).unwrap_or_default();

    RepositoryEntityCreated {
        repository: REPOSITORY,
        id: id.into(),
    }
    .dispatch()
    .await?;

    let catalog_rule = CatalogRule::find_or_fail(id).await?;

    catalog_rule.channels().sync(ids(&data, "channels")).await?;
    catalog_rule
        .customer_groups()
        .sync(ids(&data, "customer_groups"))
        .await?;

    Ok(catalog_rule)
}

/// Port of `CatalogRuleRepository::update`: the rule with its channels and customer groups.
pub async fn update(data: &Value, id: u32) -> laravel::Result<CatalogRule> {
    let data = transform_form_data(data);

    CatalogRule::find_or_fail(id).await?;

    db::table("catalog_rules")
        .filter(col("id").eq(id))
        .update(values(&data).set("updated_at", laravel::now()))
        .await?;

    RepositoryEntityUpdated {
        repository: REPOSITORY,
        id: id.into(),
    }
    .dispatch()
    .await?;

    let catalog_rule = CatalogRule::find_or_fail(id).await?;

    catalog_rule.channels().sync(ids(&data, "channels")).await?;
    catalog_rule
        .customer_groups()
        .sync(ids(&data, "customer_groups"))
        .await?;

    Ok(catalog_rule)
}

/// Port of `Webkul\CatalogRule\Repositories\CatalogRuleRepository::delete` (Prettus'
/// `BaseRepository::delete`): deletes the catalog rule with its channels, customer groups and the
/// catalog rule prices it indexed.
pub async fn delete(id: u32) -> laravel::Result<()> {
    // The channels, customer groups, rule products and rule prices go with the rule by their
    // foreign keys' `ON DELETE CASCADE`.
    CatalogRule::find_or_fail(id).await?.delete().await?;

    Ok(())
}

/// The catalog rule as its edit page reads `$catalogRule`: its columns as stored, cast as the
/// model casts them, with its channels and customer groups.
pub async fn view_data(id: u32) -> laravel::Result<Value> {
    let Some(GridRow(mut rule)) = db::table("catalog_rules")
        .filter(col("id").eq(id))
        .first::<GridRow>()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    cast(
        &mut rule,
        &["status", "end_other_rules"],
        &["condition_type", "sort_order"],
    );

    let channels = pivot_rows("catalog_rule_channels", "catalog_rule_id", id, "channel_id", "channels").await?;
    let customer_groups = pivot_rows(
        "catalog_rule_customer_groups",
        "catalog_rule_id",
        id,
        "customer_group_id",
        "customer_groups",
    )
    .await?;

    rule.insert("channels".to_owned(), Value::Array(channels));
    rule.insert("customer_groups".to_owned(), Value::Array(customer_groups));

    Ok(Value::Object(rule))
}

/// The model's `$casts` of a raw row: `array` (the conditions), `boolean` and `integer` columns.
pub fn cast(row: &mut Map<String, Value>, booleans: &[&str], integers: &[&str]) {
    if let Some(Value::String(conditions)) = row.get("conditions") {
        let conditions = serde_json::from_str(conditions).unwrap_or(Value::Null);
        row.insert("conditions".to_owned(), conditions);
    }

    for column in booleans {
        if let Some(value) = row.get_mut(*column)
            && !value.is_null()
        {
            *value = Value::Bool(crate::support::core::config::is_truthy(value));
        }
    }

    for column in integers {
        if let Some(value) = row.get_mut(*column)
            && !value.is_null()
        {
            *value = json!(php_int(value));
        }
    }
}

/// The rows of `related` a `belongsToMany` relation through `pivot` loads.
pub async fn pivot_rows(
    pivot: &str,
    foreign_key: &str,
    id: u32,
    related_key: &str,
    related: &str,
) -> laravel::Result<Vec<Value>> {
    let related_ids: Vec<u32> = db::table(pivot)
        .filter(col(foreign_key).eq(id))
        .pluck(related_key)
        .await?;

    Ok(db::table(related)
        .filter(col("id").is_in(related_ids))
        .get::<GridRow>()
        .await?
        .into_iter()
        .map(|GridRow(row)| Value::Object(row))
        .collect())
}

/// Port of `CatalogRuleRepository::getConditionAttributes`.
pub async fn condition_attributes() -> laravel::Result<Value> {
    let mut children = vec![
        json!({
            "key": "product|category_ids",
            "type": "multiselect",
            "label": trans("admin::app.marketing.promotions.catalog-rules.create.categories", &[]),
            "options": category_tree().await?,
        }),
        json!({
            "key": "product|attribute_family_id",
            "type": "select",
            "label": trans("admin::app.marketing.promotions.catalog-rules.create.attribute-family", &[]),
            "options": attribute_families().await?,
        }),
    ];

    for attribute in condition_product_attributes().await? {
        let code = attribute
            .get("code")
            .map(crate::support::core::config::display)
            .unwrap_or_default();
        let kind = attribute.get("type").cloned().unwrap_or(Value::Null);

        let options = match code.as_str() {
            "tax_category_id" => tax_categories().await?,
            "rma_rule_id" => rma_rules().await?,
            // `$attribute->options()->orderBy('sort_order')` for a select, else `$attribute->options`.
            _ => attribute_options(&attribute, kind.as_str() == Some("select")).await?,
        };

        children.push(json!({
            "key": format!("product|{code}"),
            "type": kind,
            "label": attribute.get("name").cloned().unwrap_or(Value::Null),
            "options": options,
        }));
    }

    Ok(json!([{
        "key": "product",
        "label": trans("admin::app.marketing.promotions.catalog-rules.create.product-attribute", &[]),
        "children": children,
    }]))
}

/// `toArray()` of translatable rows: each row with its translated attributes in the current
/// locale (else the fallback locale) and its `translations`.
pub async fn with_translations(
    rows: Vec<Map<String, Value>>,
    translation_table: &str,
    foreign_key: &str,
    translated: &[&str],
) -> laravel::Result<Vec<Map<String, Value>>> {
    let ids: Vec<u64> = rows
        .iter()
        .filter_map(|row| row.get("id").and_then(Value::as_u64))
        .collect();

    let translations: Vec<Map<String, Value>> = if ids.is_empty() {
        Vec::new()
    } else {
        db::table(translation_table)
            .filter(col(foreign_key).is_in(ids))
            .order_by("id")
            .get::<GridRow>()
            .await?
            .into_iter()
            .map(|GridRow(row)| row)
            .collect()
    };

    let locales = [translator::locale(), translator::fallback_locale()];

    Ok(rows
        .into_iter()
        .map(|mut row| {
            let own: Vec<&Map<String, Value>> = translations
                .iter()
                .filter(|translation| translation.get(foreign_key) == row.get("id"))
                .collect();

            let translation = locales.iter().find_map(|locale| {
                own.iter()
                    .find(|translation| translation.get("locale").and_then(Value::as_str) == Some(locale.as_str()))
            });

            for attribute in translated {
                let value = translation
                    .and_then(|translation| translation.get(*attribute).cloned())
                    .unwrap_or(Value::Null);
                row.insert((*attribute).to_owned(), value);
            }

            row.insert(
                "translations".to_owned(),
                Value::Array(own.into_iter().cloned().map(Value::Object).collect()),
            );

            row
        })
        .collect())
}

/// `CategoryRepository::getCategoryTree()`: every category by position, nested under its parent.
pub async fn category_tree() -> laravel::Result<Value> {
    let categories: Vec<Map<String, Value>> = db::table("categories")
        .order_by("position")
        .get::<GridRow>()
        .await?
        .into_iter()
        .map(|GridRow(row)| row)
        .collect();

    let categories = with_translations(
        categories,
        "category_translations",
        "category_id",
        &[
            "name",
            "description",
            "slug",
            "url_path",
            "meta_title",
            "meta_description",
            "meta_keywords",
        ],
    )
    .await?;

    // `toTree()`: the categories whose parent is not among them are the roots.
    let ids: Vec<Value> = categories.iter().filter_map(|row| row.get("id").cloned()).collect();

    fn children_of(parent: &Value, categories: &[Map<String, Value>]) -> Vec<Value> {
        categories
            .iter()
            .filter(|category| category.get("parent_id") == Some(parent))
            .map(|category| {
                let mut category = category.clone();
                let children = children_of(category.get("id").unwrap_or(&Value::Null), categories);
                category.insert("children".to_owned(), Value::Array(children));
                Value::Object(category)
            })
            .collect()
    }

    Ok(Value::Array(
        categories
            .iter()
            .filter(|category| {
                category
                    .get("parent_id")
                    .is_none_or(|parent| parent.is_null() || !ids.contains(parent))
            })
            .map(|category| {
                let mut category = category.clone();
                let children = children_of(category.get("id").unwrap_or(&Value::Null), &categories);
                category.insert("children".to_owned(), Value::Array(children));
                Value::Object(category)
            })
            .collect(),
    ))
}

/// `['id' => $row->id, 'admin_name' => $row->name]` of every row of `table`.
async fn id_and_name(table: &str) -> laravel::Result<Value> {
    Ok(Value::Array(
        db::table(table)
            .order_by("id")
            .get::<GridRow>()
            .await?
            .into_iter()
            .map(|GridRow(row)| {
                json!({
                    "id": row.get("id").cloned().unwrap_or(Value::Null),
                    "admin_name": row.get("name").cloned().unwrap_or(Value::Null),
                })
            })
            .collect(),
    ))
}

/// `getAttributeFamilies()`.
pub async fn attribute_families() -> laravel::Result<Value> {
    id_and_name("attribute_families").await
}

/// `getTaxCategories()`.
pub async fn tax_categories() -> laravel::Result<Value> {
    id_and_name("tax_categories").await
}

/// `getRMARules()`.
pub async fn rma_rules() -> laravel::Result<Value> {
    id_and_name("rma_rules").await
}

/// `$attributeRepository->findWhereNotIn('type', ['textarea', 'image', 'file'])`, translated.
pub async fn condition_product_attributes() -> laravel::Result<Vec<Map<String, Value>>> {
    let attributes = db::table("attributes")
        .filter(col("type").is_not_in(["textarea", "image", "file"]))
        .order_by("id")
        .get::<GridRow>()
        .await?
        .into_iter()
        .map(|GridRow(row)| row)
        .collect();

    with_translations(attributes, "attribute_translations", "attribute_id", &["name"]).await
}

/// `$attribute->options`, translated, in `sort_order` when `sorted`.
pub async fn attribute_options(attribute: &Map<String, Value>, sorted: bool) -> laravel::Result<Value> {
    let id = attribute.get("id").and_then(Value::as_u64).unwrap_or_default();

    let query = db::table("attribute_options").filter(col("attribute_id").eq(id));
    let query = if sorted {
        query.order_by("sort_order")
    } else {
        query.order_by("id")
    };

    let options = query
        .get::<GridRow>()
        .await?
        .into_iter()
        .map(|GridRow(row)| row)
        .collect();

    let options = with_translations(
        options,
        "attribute_option_translations",
        "attribute_option_id",
        &["label", "swatch_alt"],
    )
    .await?;

    Ok(Value::Array(options.into_iter().map(Value::Object).collect()))
}
