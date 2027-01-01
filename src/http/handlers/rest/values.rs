//! The attribute values of a card as the API reads and writes them, each in the form its type has.
use super::*;
use crate::{
    attribute::attributes,
    marketing::listeners::redirect_product_url,
    models::{attribute::Attribute, product::Product},
    product::{attribute_values, types},
    support::core::{clean_content::clean_content, rules},
};
use laravel::{numeric::Decimal, time::Timestamp};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Attributes another field or operation sets, and those only the panel does.
const MANAGED: &[&str] = &[
    "sku",
    "status",
    "visible_individually",
    "price",
    "special_price",
    "special_price_from",
    "special_price_to",
    "tax_category_id",
    "rma_rule_id",
];
/// Values the product listing keeps in 255 characters.
const SHORT: &[&str] = &["name", "product_number", "url_key"];

pub(super) fn refused(code: &'static str, pointer: String, reason: &str) -> laravel::Error {
    Problem {
        status: 422,
        code,
        extra: json!({"errors":[{"pointer":pointer,"code":reason}]}),
    }
    .into()
}

pub(super) fn managed(attribute: &Attribute) -> bool {
    MANAGED.contains(&attribute.code.as_str()) || matches!(attribute.r#type.as_str(), "image" | "file")
}

/// The attributes a product of the type takes values for through the API.
pub(super) fn of_type(family: &[Attribute], product_type: &str, without: &[String]) -> Vec<Attribute> {
    let skipped = types::skip_attributes(product_type);
    family
        .iter()
        .filter(|a| !managed(a) && !skipped.contains(&a.code.as_str()) && !without.contains(&a.code))
        .cloned()
        .collect()
}

/// The attributes a stored product takes, without those that tell its variants apart.
pub(super) async fn of_product(product: &Product) -> Result<Vec<Attribute>> {
    let family = attributes::family_attributes(product.attribute_family_id).await?;
    let card = match product.parent_id {
        Some(id) => Product::find_or_fail(id).await?,
        None => product.clone(),
    };
    let axes: Vec<String> = crate::product::configurable::super_attributes_of(&card)
        .await?
        .into_iter()
        .map(|a| a.code)
        .collect();
    Ok(of_type(&family, &product.r#type, &axes))
}

pub(super) fn locales(ctx: &Context) -> Result<Vec<String>> {
    let current = core::current();
    let channel = current.channel_by_id(ctx.channel).ok_or_else(missing)?;
    Ok(current
        .channel_locales(channel)
        .into_iter()
        .map(|l| l.code.clone())
        .collect())
}

/// The attribute each option named anywhere in the command belongs to.
pub(super) async fn options_in(body: &Value) -> Result<HashMap<u32, u32>> {
    fn collect(value: &Value, ids: &mut BTreeSet<u32>) {
        match value {
            Value::String(s) => ids.extend(parse_id(s, "opt_").ok()),
            Value::Array(items) => items.iter().for_each(|v| collect(v, ids)),
            Value::Object(items) => items.values().for_each(|v| collect(v, ids)),
            _ => {}
        }
    }
    let mut ids = BTreeSet::new();
    collect(body, &mut ids);
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let ids: Vec<u32> = ids.into_iter().collect();
    let mut options = HashMap::new();
    for row in db::query!("SELECT id,attribute_id FROM attribute_options WHERE id IN ({...ids})")
        .select()
        .await?
    {
        options.insert(row.try_get("id")?, row.try_get("attribute_id")?);
    }
    Ok(options)
}

pub(super) fn option_of(attribute: &Attribute, value: &Value, options: &HashMap<u32, u32>) -> Option<u32> {
    let id = parse_id(value.as_str()?, "opt_").ok()?;
    (options.get(&id) == Some(&attribute.id)).then_some(id)
}

/// One value of the command, `None` when it is to be removed.
#[derive(Clone)]
pub(super) struct Entry {
    pub attribute: Attribute,
    pub locale: Option<String>,
    pub value: Option<Value>,
    pointer: String,
}

/// Reads `attributes` and `translations` of a card or variant found at `at`.
pub(super) fn entries(
    body: &Value,
    at: &str,
    writable: &[Attribute],
    locales: &[String],
    options: &HashMap<u32, u32>,
    scale: u32,
) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut read = |values: &Value, at: String, locale: Option<&String>| -> Result<()> {
        for (code, value) in values.as_object().into_iter().flatten() {
            let pointer = format!("{at}/{code}");
            let attribute = writable
                .iter()
                .find(|a| &a.code == code)
                .ok_or_else(|| refused("invalid_attribute", pointer.clone(), "not_writable"))?;
            if attribute.value_per_locale != locale.is_some() {
                let reason = if locale.is_some() { "not_localized" } else { "localized" };
                return Err(refused("invalid_attribute", pointer, reason));
            }
            let value = stored(attribute, value, options, scale, &pointer)?;
            if value.is_none() && attribute.is_required {
                return Err(refused("invalid_attribute", pointer, "required"));
            }
            entries.push(Entry {
                attribute: attribute.clone(),
                locale: locale.cloned(),
                value,
                pointer,
            });
        }
        Ok(())
    };
    read(&body["attributes"], format!("{at}/attributes"), None)?;
    for (locale, values) in body["translations"].as_object().into_iter().flatten() {
        let pointer = format!("{at}/translations/{locale}");
        if !locales.contains(locale) {
            return Err(refused("invalid_locale", pointer, "unknown"));
        }
        if !values.is_object() {
            return Err(refused("invalid_input", pointer, "invalid"));
        }
        read(values, pointer, Some(locale))?;
    }
    Ok(entries)
}

/// The value as `save_values` takes it, `None` for a null or an empty text.
fn stored(
    attribute: &Attribute,
    value: &Value,
    options: &HashMap<u32, u32>,
    scale: u32,
    pointer: &str,
) -> Result<Option<Value>> {
    if value.is_null() || value.as_str().is_some_and(|s| s.trim().is_empty()) {
        return Ok(None);
    }
    let bad = |reason: &str| refused("invalid_attribute", pointer.to_owned(), reason);
    let unknown = || refused("invalid_option", pointer.to_owned(), "unknown");
    Ok(Some(match attribute.r#type.as_str() {
        "boolean" => json!(value.as_bool().ok_or_else(|| bad("type"))?),
        "select" => json!(option_of(attribute, value, options).ok_or_else(unknown)?),
        "multiselect" | "checkbox" => {
            let mut ids = Vec::new();
            for item in value.as_array().ok_or_else(|| bad("type"))? {
                let id = option_of(attribute, item, options).ok_or_else(unknown)?;
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            if ids.is_empty() {
                return Ok(None);
            }
            json!(ids)
        }
        "price" => {
            let minor = value
                .as_i64()
                .filter(|n| (0..=99_999_999_999).contains(n))
                .ok_or_else(|| bad("type"))?;
            json!(major(minor, scale))
        }
        "date" => json!(
            value
                .as_str()
                .and_then(|s| s.parse::<laravel::time::civil::Date>().ok())
                .ok_or_else(|| bad("type"))?
                .to_string()
        ),
        // The column keeps UTC.
        "datetime" => json!(
            value
                .as_str()
                .and_then(|s| s.parse::<Timestamp>().ok())
                .ok_or_else(|| bad("type"))?
                .strftime("%Y-%m-%d %H:%M:%S")
                .to_string()
        ),
        kind => {
            let text = value.as_str().ok_or_else(|| bad("type"))?;
            let limit = if SHORT.contains(&attribute.code.as_str()) {
                255
            } else {
                200_000
            };
            if text.chars().count() > limit {
                return Err(bad("too_long"));
            }
            if text.contains('\0') || (kind == "text" && text.contains(char::is_control)) {
                return Err(bad("format"));
            }
            let valid = match attribute.validation.as_deref().filter(|_| kind == "text") {
                _ if attribute.code == "url_key" => rules::Slug::matches(text),
                Some("decimal") => rules::Decimal::matches(text),
                Some("numeric") => text.trim().parse::<f64>().is_ok(),
                Some("email") => text.contains('@') && !text.starts_with('@') && !text.ends_with('@'),
                Some("url") => url::Url::parse(text).is_ok(),
                Some("regex") => attribute
                    .regex
                    .as_deref()
                    .and_then(rules::compile_delimited)
                    .is_none_or(|pattern| pattern.is_match(text)),
                _ => true,
            };
            if !valid {
                return Err(bad("format"));
            }
            if kind == "textarea" && attribute.enable_wysiwyg {
                let clean = clean_content(text);
                if clean.trim().is_empty() {
                    return Ok(None);
                }
                json!(clean)
            } else {
                json!(text)
            }
        }
    }))
}

pub(super) fn major(minor: i64, scale: u32) -> String {
    (Decimal::from(minor) / Decimal::from(10_i64.pow(scale))).to_string()
}

pub(super) fn minor(value: &Decimal, scale: u32) -> Result<i64> {
    (value.clone() * Decimal::from(10_i64.pow(scale)))
        .round(0)
        .to_i64()
        .ok_or_else(|| problem(409, "amount_out_of_range"))
}

/// The digits of the channel's base currency.
pub(super) fn base_scale() -> Result<u32> {
    let code = core::current().base_currency_code();
    Ok(orders::money(None, &code)?["scale"].as_u64().ok_or_else(invalid)? as u32)
}

/// A value of a managed attribute, `None` when the family does not have it.
pub(super) fn managed_entry(
    family: &[Attribute],
    code: &str,
    value: impl Into<Option<Value>>,
    pointer: &str,
) -> Option<Entry> {
    let attribute = family.iter().find(|a| a.code == code)?;
    Some(Entry {
        attribute: attribute.clone(),
        locale: None,
        value: value.into(),
        pointer: pointer.to_owned(),
    })
}

/// A price the command gives in minor units. The family has to keep prices.
pub(super) fn price_entry(family: &[Attribute], minor: i64, scale: u32, pointer: &str) -> Result<Entry> {
    managed_entry(family, "price", json!(major(minor, scale)), pointer)
        .ok_or_else(|| refused("invalid_attribute", pointer.to_owned(), "not_writable"))
}

/// The tax category of the command, when it names one.
pub(super) async fn tax_entry(body: &Value, family: &[Attribute]) -> Result<Option<Entry>> {
    let Some(value) = body.get("tax_category_id") else {
        return Ok(None);
    };
    let unknown = || refused("invalid_tax_category", "/tax_category_id".to_owned(), "unknown");
    if let Some(id) = value.as_i64() {
        let known = db::query!("SELECT EXISTS(SELECT 1 FROM tax_categories WHERE id={id})")
            .scalar::<bool>()
            .await?;
        if known != Some(true) {
            return Err(unknown());
        }
    }
    let value = (!value.is_null()).then(|| value.clone());
    managed_entry(family, "tax_category_id", value, "/tax_category_id")
        .map(Some)
        .ok_or_else(unknown)
}

/// A variant without an address of its own is found under its SKU, as the panel names it.
pub(super) fn addresses(
    writable: &[Attribute],
    given: &[Entry],
    locales: &[String],
    sku: &str,
    at: &str,
) -> Vec<Entry> {
    let Some(attribute) = writable.iter().find(|a| a.code == "url_key") else {
        return Vec::new();
    };
    let places: Vec<Option<String>> = if attribute.value_per_locale {
        locales.iter().cloned().map(Some).collect()
    } else {
        vec![None]
    };
    places
        .into_iter()
        .filter(|locale| {
            !given
                .iter()
                .any(|e| e.attribute.id == attribute.id && &e.locale == locale)
        })
        .map(|locale| Entry {
            attribute: attribute.clone(),
            locale,
            value: Some(json!(sku)),
            pointer: format!("{at}/sku"),
        })
        .collect()
}

/// Copies the card's values of the attributes to a variant that has none of its own.
pub(super) async fn inherit(card: &Product, variant: &Product, attributes: &[u32]) -> Result<()> {
    if attributes.is_empty() {
        return Ok(());
    }
    let (from, to) = (card.id, variant.id);
    db::query!(
        "INSERT INTO product_attribute_values(product_id,attribute_id,channel,locale,unique_id,
          text_value,boolean_value,integer_value,float_value,datetime_value,date_value,json_value)
        SELECT {to},attribute_id,channel,locale,concat_ws('|',channel,locale,{to}::text,attribute_id::text),
          text_value,boolean_value,integer_value,float_value,datetime_value,date_value,json_value
        FROM product_attribute_values WHERE product_id={from} AND attribute_id IN ({...attributes}) ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;
    Ok(())
}

/// Serialises the commands that claim one of the names until their transactions end.
pub(super) async fn reserve(names: BTreeSet<String>) -> Result<()> {
    for name in names {
        let lock = format!("rr-catalog:{name}");
        db::query!("SELECT pg_advisory_xact_lock(hashtextextended({lock},0))")
            .statement()
            .await?;
    }
    Ok(())
}

/// Serialises the commands that claim one of the unique values.
pub(super) async fn reserve_values<'a>(entries: impl Iterator<Item = &'a Entry>) -> Result<()> {
    reserve(
        entries
            .filter_map(|e| Some(format!("{}:{}", e.attribute.code, unique_text(e)?)))
            .collect(),
    )
    .await
}

fn unique_text(entry: &Entry) -> Option<&str> {
    let text = entry.value.as_ref().and_then(Value::as_str)?;
    (entry.attribute.is_unique && entry.attribute.column_name() == "text_value").then_some(text)
}

/// Saves the values of the product in the command's channel.
pub(super) async fn save(ctx: &Context, product: &Product, entries: &[Entry]) -> Result<()> {
    let pid = product.id;
    let mut groups: BTreeMap<Option<&String>, Vec<&Entry>> = BTreeMap::new();
    for entry in entries {
        unique(product, entry).await?;
        if entry.attribute.code == "url_key"
            && let (Some(locale), Some(key)) = (&entry.locale, entry.value.as_ref().and_then(Value::as_str))
        {
            let attribute = entry.attribute.id;
            let previous = db::query!(
                "SELECT text_value FROM product_attribute_values
                WHERE product_id={pid} AND attribute_id={attribute} AND locale={locale}"
            )
            .scalar::<Option<String>>()
            .await?
            .flatten();
            redirect_product_url(&json!(previous), key, locale).await?;
        }
        groups.entry(entry.locale.as_ref()).or_default().push(entry);
    }
    for (locale, entries) in groups {
        let mut data = json!({"channel":ctx.code,"locale":locale});
        let mut attributes = Vec::new();
        for entry in entries {
            let Some(value) = &entry.value else {
                let attribute = entry.attribute.id;
                let channel = entry.attribute.value_per_channel.then_some(ctx.code.as_str());
                let locale = locale.map(String::as_str);
                db::query!(
                    "DELETE FROM product_attribute_values WHERE product_id={pid} AND attribute_id={attribute}
                    AND ({channel}::text IS NULL OR channel={channel}) AND ({locale}::text IS NULL OR locale={locale})"
                )
                .statement()
                .await?;
                continue;
            };
            data[&entry.attribute.code] = value.clone();
            attributes.push(entry.attribute.clone());
        }
        attribute_values::save_values(&data, product, &attributes, &[], "").await?;
    }
    Ok(())
}

/// A value no other product may hold, and an address no other page answers at.
async fn unique(product: &Product, entry: &Entry) -> Result<()> {
    let attribute = &entry.attribute;
    let Some(text) = unique_text(entry) else {
        return Ok(());
    };
    let address = attribute.code == "url_key";
    let (pid, aid) = (product.id, attribute.id);
    let taken = db::query!(
        "SELECT EXISTS(SELECT 1 FROM product_attribute_values WHERE attribute_id={aid} AND text_value={text} AND product_id<>{pid})
        OR ({address} AND ({text}='categories' OR EXISTS(SELECT 1 FROM category_translations WHERE slug={text})))"
    )
    .scalar::<bool>()
    .await?;
    if taken == Some(true) {
        return Err(Problem {
            status: 409,
            code: if address {
                "url_key_exists"
            } else {
                "attribute_not_unique"
            },
            extra: json!({"errors":[{"pointer":entry.pointer,"code":"taken"}]}),
        }
        .into());
    }
    Ok(())
}

/// Every writable attribute with the value stored in the channel, null where there is none.
pub(super) async fn show(ctx: &Context, product: &Product) -> Result<(Value, Value)> {
    let scale = base_scale()?;
    let (pid, channel) = (product.id, &ctx.code);
    let mut stored: HashMap<(u32, Option<String>), Value> = HashMap::new();
    for row in db::query!(
        "SELECT v.attribute_id,v.locale,a.type,v.text_value,v.boolean_value,v.integer_value,v.float_value,
        v.date_value::text AS date_value,to_char(v.datetime_value,'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS moment FROM product_attribute_values v JOIN attributes a ON a.id=v.attribute_id
        WHERE v.product_id={pid} AND (v.channel IS NULL OR v.channel={channel}) ORDER BY v.id"
    )
    .select()
    .await?
    {
        let text = row
            .try_get::<Option<String>>("text_value")?
            .filter(|s| !s.is_empty());
        let value = match row.try_get::<String>("type")?.as_str() {
            "boolean" => json!(row.try_get::<Option<bool>>("boolean_value")?),
            "select" => json!(
                row.try_get::<Option<i32>>("integer_value")?
                    .map(|id| format!("opt_{id}"))
            ),
            "multiselect" | "checkbox" => json!(text.map(|ids| {
                ids.split(',')
                    .map(|id| format!("opt_{}", id.trim()))
                    .collect::<Vec<_>>()
            })),
            "price" => json!(
                row.try_get::<Option<Decimal>>("float_value")?
                    .map(|n| minor(&n, scale))
                    .transpose()?
            ),
            "date" => json!(row.try_get::<Option<String>>("date_value")?),
            "datetime" => json!(row.try_get::<Option<String>>("moment")?),
            _ => json!(text),
        };
        stored.insert((row.try_get("attribute_id")?, row.try_get("locale")?), value);
    }
    let mut values = json!({});
    let mut translations = json!({});
    let locales = locales(ctx)?;
    for locale in &locales {
        translations[locale] = json!({});
    }
    for attribute in of_product(product).await? {
        if attribute.value_per_locale {
            for locale in &locales {
                translations[locale][&attribute.code] =
                    stored.remove(&(attribute.id, Some(locale.clone()))).unwrap_or_default();
            }
        } else {
            values[&attribute.code] = stored.remove(&(attribute.id, None)).unwrap_or_default();
        }
    }
    Ok((values, translations))
}
