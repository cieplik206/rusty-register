use std::collections::{BTreeMap, BTreeSet};

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::models::product::Product;
use crate::product::card_family::{
    ProductCardFamily as Family, ProductCardFamilyMember as Member, ProductSizeChart as Chart,
};
use crate::support::{core, translator::trans};

fn invalid(key: &str) -> laravel::Error {
    laravel::abort_with(422, trans(&format!("admin::app.catalog.presentation.{key}"), &[]))
}

fn form<T: serde::de::DeserializeOwned>() -> laravel::Result<T> {
    serde_json::from_value(Value::Object(super::request_all())).map_err(|_| invalid("invalid-form"))
}

fn revision(value: &Value) -> String {
    hex::encode(Sha256::digest(value.to_string().as_bytes()))
}

fn check_revision(sent: &str, current: &Value) -> laravel::Result<()> {
    if sent != revision(current) {
        return Err(laravel::abort_with(
            409,
            trans("admin::app.catalog.presentation.conflict", &[]),
        ));
    }
    Ok(())
}

async fn validate_locale(locale: &str) -> laravel::Result<()> {
    if !core::load()
        .await?
        .all_locales()
        .iter()
        .any(|entry| entry.code == locale)
    {
        return Err(invalid("invalid-locale"));
    }
    Ok(())
}

async fn family_data(product_id: u32) -> laravel::Result<Value> {
    let Some(member) = Member::query()
        .filter(Member::product_id.eq(product_id))
        .first()
        .await?
    else {
        return Ok(Value::Null);
    };
    let family = Family::find_or_fail(member.family_id).await?;
    let members = Member::query()
        .filter(Member::family_id.eq(family.id))
        .order_by(Member::position)
        .order_by(Member::product_id)
        .get()
        .await?;
    let products = Product::query()
        .filter(Product::id.is_in(members.iter().map(|m| m.product_id).collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .map(|p| (p.id, p.sku))
        .collect::<BTreeMap<_, _>>();
    let rows = members
        .iter()
        .map(|m| {
            json!({"product_id": m.product_id, "sku": products.get(&m.product_id),
        "labels": m.labels, "position": m.position })
        })
        .collect::<Vec<_>>();
    Ok(json!({"id":family.id, "labels":family.labels,"members":rows, "ordered":family.order_verified}))
}

async fn charts(product_id: u32) -> laravel::Result<Value> {
    Ok(Chart::query()
        .filter(Chart::product_id.eq(product_id))
        .first()
        .await?
        .map_or_else(|| json!({}), |c| c.tables))
}

pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    crate::admin_ui::authorize("catalog.products.edit")?;
    let product = Product::find_or_fail(id).await?;
    let core = core::load().await?;
    let family = family_data(id).await?;
    let tables = charts(id).await?;
    Ok(crate::admin_ui::page(
        "admin.catalog.products.presentation",
        json!({
            "product": {"id":product.id,"sku":product.sku,"parent_id":product.parent_id},
            "locales": core.all_locales().iter().map(|l| json!({"code":l.code,"name":l.name})).collect::<Vec<_>>(),
            "initialLocale":core.requested_locale_code(), "family":family, "familyRevision":revision(&family),
            "tables":tables, "chartRevision":revision(&tables)
        }),
    )
    .into_response())
}

#[derive(Deserialize)]
struct FamilyForm {
    revision: String,
    locale: String,
    label: String,
    members: Vec<MemberForm>,
}

#[derive(Deserialize)]
struct MemberForm {
    sku: String,
    label: String,
}

pub async fn update_family(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    crate::admin_ui::authorize("catalog.products.edit")?;
    let form: FamilyForm = form()?;
    validate_locale(&form.locale).await?;
    let skus = form
        .members
        .iter()
        .map(|m| m.sku.trim().to_owned())
        .collect::<BTreeSet<_>>();
    if (!skus.is_empty() && skus.len() < 2)
        || skus.len() != form.members.len()
        || skus.contains("")
        || skus.len() > 500
        || form.label.chars().count() > 255
        || form.members.iter().any(|m| m.label.chars().count() > 255)
    {
        return Err(invalid("invalid-family"));
    }

    let (affected, family) = db::transaction(async |_| {
        // Lock cards in a stable order so two editors cannot simultaneously assign a free card.
        let products = Product::query()
            .filter(Product::id.eq(id) | Product::sku.is_in(skus.iter().cloned().collect::<Vec<_>>()))
            .order_by(Product::id)
            .lock_for_update()
            .get()
            .await?;
        let root = products
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| laravel::abort(404))?;
        if root.parent_id.is_some()
            || (!skus.is_empty() && !skus.contains(&root.sku))
            || products.iter().any(|p| p.parent_id.is_some())
        {
            return Err(invalid("invalid-family"));
        }
        let current = Member::query().filter(Member::product_id.eq(id)).first().await?;
        let old_family = match current {
            Some(m) => {
                Family::query()
                    .filter(Family::id.eq(m.family_id))
                    .lock_for_update()
                    .first()
                    .await?
            }
            None => None,
        };
        let before = family_data(id).await?;
        check_revision(&form.revision, &before)?;
        let mut affected: BTreeSet<u32> = products.iter().map(|p| p.id).collect();
        if let Some(rows) = before["members"].as_array() {
            affected.extend(rows.iter().filter_map(|m| m["product_id"].as_u64()).map(|id| id as u32));
        }
        if skus.is_empty() {
            if let Some(family) = old_family {
                Family::query().filter(Family::id.eq(family.id)).delete().await?;
            }
        } else {
            if products.len() != skus.len() {
                return Err(invalid("unknown-sku"));
            }
            let old_id = old_family.as_ref().map(|f| f.id);
            let product_ids = products.iter().map(|p| p.id).collect::<Vec<_>>();
            let existing = Member::query()
                .filter(Member::product_id.is_in(product_ids.clone()))
                .get()
                .await?;
            if existing.iter().any(|m| Some(m.family_id) != old_id) {
                return Err(invalid("already-assigned"));
            }
            let mut labels = old_family.as_ref().map_or_else(|| json!({}), |f| f.labels.clone());
            labels[&form.locale] = json!(form.label.trim());
            let family_id = if let Some(f) = old_family {
                update!(Family::query().filter(Family::id.eq(f.id)) {labels:labels,order_verified:true}).await?;
                f.id
            } else {
                create!(Family {
                    labels: labels,
                    order_verified: true
                })
                .await?
                .id
            };
            Member::query()
                .filter(Member::family_id.eq(family_id) & Member::product_id.is_not_in(product_ids))
                .delete()
                .await?;
            let products = products
                .iter()
                .map(|p| (p.sku.as_str(), p.id))
                .collect::<BTreeMap<_, _>>();
            for (position, input) in form.members.iter().enumerate() {
                let product_id = products[input.sku.trim()];
                let existing = existing.iter().find(|m| m.product_id == product_id);
                let mut labels = existing.map_or_else(|| json!({}), |m| m.labels.clone());
                labels[&form.locale] = json!(input.label.trim());
                if let Some(m) = existing {
                    update!(Member::query().filter(Member::id.eq(m.id)) {position:position as u32, labels:labels})
                        .await?;
                } else {
                    create!(Member {
                        family_id: family_id,
                        product_id: product_id,
                        position: position as u32,
                        labels: labels
                    })
                    .await?;
                }
            }
        }
        Ok((affected, family_data(id).await?))
    })
    .await?;
    for product in Product::query()
        .filter(Product::id.is_in(affected.into_iter().collect::<Vec<_>>()))
        .get()
        .await?
    {
        crate::fpc::listeners::product::after_update(&product).await?;
    }
    Ok(Json(json!({"family":family,"revision":revision(&family)})))
}

#[derive(Deserialize)]
struct ChartForm {
    revision: String,
    locale: String,
    #[serde(deserialize_with = "Option::deserialize")]
    chart: Option<Table>,
}

#[derive(Deserialize)]
struct Table {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}

pub async fn update_chart(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    crate::admin_ui::authorize("catalog.products.edit")?;
    let form: ChartForm = form()?;
    validate_locale(&form.locale).await?;
    if let Some(table) = &form.chart
        && (table.headers.is_empty()
            || table.headers.len() > 64
            || table.headers.iter().any(|s| s.trim().is_empty() || s.len() > 1024)
            || table.rows.is_empty()
            || table.rows.len() > 500
            || table
                .rows
                .iter()
                .any(|r| r.len() != table.headers.len() || r.iter().any(|s| s.len() > 1024)))
    {
        return Err(invalid("invalid-chart"));
    }
    let (product, tables) = db::transaction(async |_| {
        let product = Product::query()
            .filter(Product::id.eq(id))
            .lock_for_update()
            .first()
            .await?
            .ok_or_else(|| laravel::abort(404))?;
        let mut tables = charts(id).await?;
        check_revision(&form.revision, &tables)?;
        if let Some(table) = form.chart {
            tables[&form.locale]["headers"] = json!(table.headers);
            tables[&form.locale]["rows"] = json!(table.rows);
        } else if let Some(map) = tables.as_object_mut() {
            map.remove(&form.locale);
        }
        let query = || Chart::query().filter(Chart::product_id.eq(id));
        if tables.as_object().is_some_and(|m| m.is_empty()) {
            query().delete().await?;
        } else if query().exists().await? {
            update!(query() {tables:tables.clone()}).await?;
        } else {
            create!(Chart {
                product_id: id,
                tables: tables.clone()
            })
            .await?;
        }
        Ok((product, tables))
    })
    .await?;
    crate::fpc::listeners::product::after_update(&product).await?;
    Ok(Json(json!({"tables":tables,"revision":revision(&tables)})))
}
