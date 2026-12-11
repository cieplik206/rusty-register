//! Channel-specific document roles and the exact versions accepted when an order is placed.
use std::collections::BTreeSet;

use laravel::db;
use laravel::model::{create, model};
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::Value;

use super::versions::{self, PageVersion};
use crate::models::core::{Channel, Locale};

#[model(table = "cms_document_roles")]
pub struct DocumentRole {
    pub id: u32,
    pub channel_id: u32,
    pub cms_page_id: u32,
    pub role: String,
    pub required_at_checkout: bool,
}

#[model(table = "cart_document_acceptances")]
pub struct CartAcceptance {
    pub id: u32,
    pub cart_id: u32,
    pub locale: String,
    pub version_ids: Value,
    pub accepted_at: Timestamp,
}

pub async fn for_cart(cart_id: u32) -> laravel::Result<Option<CartAcceptance>> {
    CartAcceptance::query()
        .filter(CartAcceptance::cart_id.eq(cart_id))
        .first()
        .await
}

#[model(table = "order_documents")]
pub struct OrderDocument {
    pub id: u32,
    pub order_id: u32,
    pub role: String,
    pub locale: String,
    pub version_id: u32,
    pub version_number: u32,
    pub content: Value,
    pub accepted_at: Timestamp,
}

#[derive(Serialize)]
pub struct RequiredDocument {
    pub role: String,
    pub version: PageVersion,
}

/// Assigns one role in one channel. Call from the shop's seeder or CMS configuration.
pub async fn assign(channel_id: u32, role: &str, page_id: u32, required_at_checkout: bool) -> laravel::Result<()> {
    if role.trim().is_empty() || role.len() > 80 {
        return Err(laravel::abort(422));
    }
    db::transaction(async |_| {
        lock_channel(channel_id).await?;
        versions::lock_page(page_id).await?;
        if !db::table("cms_page_channels")
            .filter(db::col("cms_page_id").eq(page_id))
            .filter(db::col("channel_id").eq(channel_id))
            .exists()
            .await?
        {
            return Err(laravel::abort(422));
        }
        let translations = crate::models::cms::PageTranslation::query()
            .filter(crate::models::cms::PageTranslation::cms_page_id.eq(page_id))
            .get()
            .await?;
        for translation in translations {
            versions::observe(page_id, &translation.locale).await?;
        }
        let query = || {
            db::table("cms_document_roles")
                .filter(db::col("channel_id").eq(channel_id))
                .filter(db::col("role").eq(role))
        };
        let values = db::Values::new()
            .set("cms_page_id", page_id)
            .set("required_at_checkout", required_at_checkout);
        if query().exists().await? {
            query().update(values).await?;
        } else {
            db::table("cms_document_roles")
                .insert(values.set("channel_id", channel_id).set("role", role))
                .await?;
        }
        Ok(())
    })
    .await
}

async fn lock_channel(channel_id: u32) -> laravel::Result<()> {
    Channel::query()
        .filter(Channel::id.eq(channel_id))
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    Ok(())
}

pub async fn required(channel_id: u32, locale: &str) -> laravel::Result<Vec<RequiredDocument>> {
    let roles = DocumentRole::query()
        .filter(DocumentRole::channel_id.eq(channel_id) & DocumentRole::required_at_checkout.eq(true))
        .order_by(DocumentRole::cms_page_id)
        .order_by(DocumentRole::role)
        .get()
        .await?;
    if roles.is_empty() {
        return Ok(Vec::new());
    }
    let channel = Channel::find_or_fail(channel_id).await?;
    let fallback = Locale::find_or_fail(channel.default_locale_id).await?.code;
    let mut result = Vec::new();
    for role in roles {
        let v = match versions::published(role.cms_page_id, channel_id, locale).await? {
            Some(v) => Some(v),
            None if locale != fallback => versions::published(role.cms_page_id, channel_id, &fallback).await?,
            None => None,
        }
        .ok_or_else(|| laravel::abort_with(422, "A required checkout document is unavailable."))?;
        result.push(RequiredDocument {
            role: role.role,
            version: v,
        });
    }
    Ok(result)
}

fn accepted_ids(accepted: &Value) -> laravel::Result<BTreeSet<u32>> {
    match accepted {
        Value::Null => Ok(BTreeSet::new()),
        Value::Array(values) => values
            .iter()
            .map(|v| {
                v.as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(|| laravel::abort(422))
            })
            .collect(),
        _ => Err(laravel::abort(422)),
    }
}

fn verify(documents: &[RequiredDocument], sent: &BTreeSet<u32>) -> laravel::Result<()> {
    let expected: BTreeSet<u32> = documents.iter().map(|d| d.version.id).collect();
    if &expected != sent {
        return Err(laravel::abort_with(
            422,
            "Please review and accept the current checkout documents.",
        ));
    }
    Ok(())
}

/// Holds the customer's explicit choice on the cart so a redirect/callback can finish the same order.
pub async fn prepare_cart(
    cart: &crate::models::checkout::Cart,
    locale: &str,
    accepted: Option<&Value>,
) -> laravel::Result<()> {
    let channel = cart.channel_id;
    let previous = for_cart(cart.id).await?;
    let ids = accepted
        .or_else(|| previous.as_ref().map(|p| &p.version_ids))
        .unwrap_or(&Value::Null);
    let locale = if accepted.is_none() {
        previous.as_ref().map_or(locale, |p| p.locale.as_str())
    } else {
        locale
    };
    let docs = required(channel, locale).await?;
    verify(&docs, &accepted_ids(ids)?)?;
    if accepted.is_some() && (!docs.is_empty() || previous.is_some()) {
        db::table("cart_document_acceptances")
            .upsert(
                db::Values::new()
                    .set("cart_id", cart.id)
                    .set("locale", locale)
                    .set("version_ids", ids.clone())
                    .set("accepted_at", laravel::now()),
                ["cart_id"],
                db::Values::new()
                    .set("locale", db::excluded("locale"))
                    .set("version_ids", db::excluded("version_ids"))
                    .set("accepted_at", db::excluded("accepted_at")),
            )
            .await?;
    }
    Ok(())
}

/// A payment plugin creating an order through `sales::order_creation::create` can set
/// `accepted_document_versions` and `document_locale` on its order payload. Only the server's
/// current, channel-scoped versions are accepted; the snapshot remains readable after page deletion.
pub(crate) async fn record(
    order_id: u32,
    cart_id: Option<i32>,
    channel_id: u32,
    locale: &str,
    accepted: &Value,
) -> laravel::Result<()> {
    let sent = accepted_ids(accepted)?;
    // Checkouts share locks; only a concurrent policy change or publication needs to wait.
    Channel::query()
        .filter(Channel::id.eq(channel_id))
        .shared_lock()
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let roles = DocumentRole::query()
        .filter(DocumentRole::channel_id.eq(channel_id) & DocumentRole::required_at_checkout.eq(true))
        .order_by(DocumentRole::cms_page_id)
        .get()
        .await?;
    if roles.is_empty() && sent.is_empty() {
        return Ok(());
    }
    if !roles.is_empty() {
        use crate::models::cms::Page;
        Page::query()
            .filter(Page::id.is_in(roles.iter().map(|r| r.cms_page_id).collect::<Vec<_>>()))
            .order_by(Page::id)
            .shared_lock()
            .get()
            .await?;
    }
    let documents = required(channel_id, locale).await?;
    verify(&documents, &sent)?;
    let accepted_at = if let Some(id) = cart_id.and_then(|id| u32::try_from(id).ok())
        && let Some(cart) = for_cart(id).await?
        && cart.locale == locale
        && accepted_ids(&cart.version_ids)? == sent
    {
        cart.accepted_at
    } else {
        laravel::now().timestamp()
    };
    for document in documents {
        let v = document.version;
        create!(OrderDocument {
            order_id: order_id,
            role: document.role,
            locale: v.locale,
            version_id: v.id,
            version_number: v.number,
            content: v.content,
            accepted_at: accepted_at
        })
        .await?;
    }
    Ok(())
}

pub async fn for_order(order_id: u32) -> laravel::Result<Vec<OrderDocument>> {
    OrderDocument::query()
        .filter(OrderDocument::order_id.eq(order_id))
        .order_by(OrderDocument::role)
        .get()
        .await
}
