//! The identifiers a client needs to describe a card: categories, attributes and their options.
use super::{values::refused, *};
use crate::{
    attribute::attribute_options::{self, AttributeOptionData, SwatchValue},
    models::attribute::Attribute,
};
use std::collections::HashMap;

pub(super) async fn read(ctx: &Context) -> Result<Reply> {
    let after = ctx.position()?.and_then(|v| v.as_i64()).unwrap_or_default();
    let limit = ctx.limit()?;
    let take = limit as i64 + 1;
    let ch = ctx.channel;
    let mut items: Vec<(i64, Value)> = Vec::new();
    match ctx.op {
        Op::ListCategories => {
            for row in db::query!(
                "SELECT c.id::bigint AS id,c.parent_id,c.position,c.status,c.id=r.id AS root,
                (SELECT coalesce(jsonb_object_agg(t.locale,jsonb_build_object('name',t.name,'slug',t.slug)),jsonb_build_object())
                 FROM category_translations t WHERE t.category_id=c.id) AS texts
                FROM channels h JOIN categories r ON r.id=h.root_category_id JOIN categories c ON c._lft BETWEEN r._lft AND r._rgt
                WHERE h.id={ch} AND c.id>{after} ORDER BY c.id LIMIT {take}"
            )
            .select()
            .await?
            {
                let id: i64 = row.try_get("id")?;
                let parent = row
                    .try_get::<Option<i32>>("parent_id")?
                    .filter(|_| row.try_get::<bool>("root").is_ok_and(|root| !root));
                items.push((
                    id,
                    json!({"id":format!("cat_{id}"),"parent_id":parent.map(|p| format!("cat_{p}")),
                    "position":row.try_get::<i32>("position")?,"active":row.try_get::<bool>("status")?,
                    "translations":row.try_get::<Value>("texts")?}),
                ));
            }
        }
        Op::ListFamilies => {
            for row in db::query!(
                "SELECT id::bigint AS id,code,name FROM attribute_families WHERE id>{after} ORDER BY id LIMIT {take}"
            )
            .select()
            .await?
            {
                let id: i64 = row.try_get("id")?;
                items.push((
                    id,
                    json!({"id":format!("fam_{id}"),"code":row.try_get::<String>("code")?,"name":row.try_get::<String>("name")?}),
                ));
            }
        }
        Op::ListFamilyAttributes => items = attributes(ctx, after, take).await?,
        Op::ListTaxCategories => {
            for row in db::query!(
                "SELECT id::bigint AS id,code,name FROM tax_categories WHERE id>{after} ORDER BY id LIMIT {take}"
            )
            .select()
            .await?
            {
                items.push(raw(&row)?);
            }
        }
        _ => {
            for row in db::query!(
                "SELECT id::bigint AS id,code,name FROM customer_groups WHERE id>{after} ORDER BY id LIMIT {take}"
            )
            .select()
            .await?
            {
                items.push(raw(&row)?);
            }
        }
    }
    let more = items.len() > limit;
    items.truncate(limit);
    let next = match items.last() {
        Some((id, _)) if more => Some(ctx.cursor(json!(id))?),
        _ => None,
    };
    let items: Vec<Value> = items.into_iter().map(|(_, item)| item).collect();
    Ok(ok(json!({"items":items,"next_cursor":next})))
}

/// Tax categories and customer groups keep the plain numbers the price fields already use.
fn raw(row: &db::Row) -> Result<(i64, Value)> {
    let id: i64 = row.try_get("id")?;
    Ok((
        id,
        json!({"id":id,"code":row.try_get::<String>("code")?,"name":row.try_get::<String>("name")?}),
    ))
}

async fn attributes(ctx: &Context, after: i64, take: i64) -> Result<Vec<(i64, Value)>> {
    let family = ctx.id("family_id", "fam_")?;
    let rows = db::query!(
        "SELECT a.id::bigint AS id,(SELECT coalesce(jsonb_object_agg(t.locale,t.name),jsonb_build_object())
          FROM attribute_translations t WHERE t.attribute_id=a.id) AS names
        FROM attributes a WHERE a.id>{after} AND a.id IN (SELECT m.attribute_id FROM attribute_group_mappings m
          JOIN attribute_groups g ON g.id=m.attribute_group_id WHERE g.attribute_family_id={family}) ORDER BY a.id LIMIT {take}"
    )
    .select()
    .await?;
    if rows.is_empty() {
        let known = db::query!("SELECT EXISTS(SELECT 1 FROM attribute_families WHERE id={family})")
            .scalar::<bool>()
            .await?;
        return if known == Some(true) {
            Ok(Vec::new())
        } else {
            Err(missing())
        };
    }
    let mut names: HashMap<u32, Value> = HashMap::new();
    for row in &rows {
        names.insert(row.try_get::<i64>("id")? as u32, row.try_get("names")?);
    }
    let ids: Vec<u32> = names.keys().copied().collect();
    let mut options: HashMap<u32, Vec<Value>> = HashMap::new();
    for row in db::query!(
        "SELECT o.id,o.attribute_id,o.admin_name,o.sort_order,o.swatch_value,
        (SELECT coalesce(jsonb_object_agg(t.locale,t.label),jsonb_build_object()) FROM attribute_option_translations t
         WHERE t.attribute_option_id=o.id) AS labels
        FROM attribute_options o WHERE o.attribute_id IN ({...ids}) ORDER BY o.sort_order,o.id"
    )
    .select()
    .await?
    {
        options.entry(row.try_get("attribute_id")?).or_default().push(json!({
            "id":format!("opt_{}", row.try_get::<u32>("id")?),"name":row.try_get::<Option<String>>("admin_name")?,
            "position":row.try_get::<Option<i32>>("sort_order")?,"swatch":row.try_get::<Option<String>>("swatch_value")?,
            "labels":row.try_get::<Value>("labels")?}));
    }
    Ok(Attribute::query()
        .filter(Attribute::id.is_in(ids))
        .order_by(Attribute::id)
        .get()
        .await?
        .into_iter()
        .map(|a| {
            let choices = takes_options(&a).then(|| options.remove(&a.id).unwrap_or_default());
            (
                i64::from(a.id),
                json!({"id":format!("attr_{}", a.id),"code":a.code,"type":a.r#type,"name":a.admin_name,
                "names":names.remove(&a.id),"writable":!values::managed(&a),"required":a.is_required,"unique":a.is_unique,
                "localized":a.value_per_locale,"per_channel":a.value_per_channel,
                "configurable":a.is_configurable && a.r#type == "select","html":a.r#type == "textarea" && a.enable_wysiwyg,
                "validation":a.validation.filter(|v| !v.is_empty()),"regex":a.regex.filter(|v| !v.is_empty()),
                "swatch_type":a.swatch_type.filter(|v| !v.is_empty()),"options":choices}),
            )
        })
        .collect())
}

fn takes_options(attribute: &Attribute) -> bool {
    matches!(attribute.r#type.as_str(), "select" | "multiselect" | "checkbox") && !values::managed(attribute)
}

/// Adds an option the attribute lacks. The attribute is locked, so two clients cannot add one twice.
pub(super) async fn create_option(ctx: &Context) -> Result<Reply> {
    let id = ctx.id("attribute_id", "attr_")?;
    let attribute = Attribute::query()
        .filter(Attribute::id.eq(id))
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(missing)?;
    if !takes_options(&attribute) {
        return Err(problem(409, "attribute_without_options"));
    }
    let name = ctx.string("name")?.trim();
    if let Some(row) = db::query!(
        "SELECT id,admin_name FROM attribute_options WHERE attribute_id={id} AND lower(trim(admin_name))=lower({name}) ORDER BY id LIMIT 1"
    )
    .select_one()
    .await?
    {
        return Err(Problem {
            status: 409,
            code: "option_exists",
            extra: json!({"existing":{"id":format!("opt_{}", row.try_get::<u32>("id")?),"name":row.try_get::<String>("admin_name")?}}),
        }
        .into());
    }
    let locales = values::locales(ctx)?;
    let mut labels = json!({});
    for (locale, label) in ctx.body["labels"].as_object().into_iter().flatten() {
        let pointer = format!("/labels/{locale}");
        if !locales.contains(locale) {
            return Err(refused("invalid_locale", pointer, "unknown"));
        }
        let label = label
            .as_str()
            .filter(|s| !s.trim().is_empty() && s.chars().count() <= 255 && !s.contains(char::is_control))
            .ok_or_else(|| refused("invalid_input", pointer, "invalid"))?;
        labels[locale] = json!({"label":label});
    }
    let swatch = ctx.body["swatch"].as_str();
    if let Some(swatch) = swatch {
        let hex = |s: &str| matches!(s.len(), 3 | 6) && s.bytes().all(|b| b.is_ascii_hexdigit());
        let valid = match attribute.swatch_type.as_deref() {
            Some("color") => swatch.strip_prefix('#').is_some_and(hex),
            Some("text") => true,
            _ => false,
        };
        if !valid {
            return Err(refused("invalid_input", "/swatch".to_owned(), "invalid"));
        }
    }
    let position = match ctx.body["position"].as_i64() {
        Some(n) => n,
        None => {
            db::query!("SELECT (coalesce(max(sort_order),0)+1)::bigint FROM attribute_options WHERE attribute_id={id}")
                .scalar::<i64>()
                .await?
                .unwrap_or(1)
        }
    };
    let option = attribute_options::create_translated(
        AttributeOptionData {
            attribute_id: Some(id),
            admin_name: Some(name.to_owned()),
            sort_order: i32::try_from(position).ok(),
            swatch_value: swatch.map(|s| SwatchValue::Value(s.to_owned())),
            ..Default::default()
        },
        &labels,
    )
    .await?;
    Ok(Reply {
        status: 201,
        ..ok(
            json!({"id":format!("opt_{}", option.id),"attribute_id":format!("attr_{id}"),"name":name,
            "position":position,"swatch":swatch,"labels":ctx.body.get("labels").cloned().unwrap_or_else(|| json!({}))}),
        )
    })
}
