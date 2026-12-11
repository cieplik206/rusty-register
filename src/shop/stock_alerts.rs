use laravel::db;
use laravel::mail::{self, Address, Mailable, Message};
use laravel::prelude::*;
use laravel::queue::{self, Queueable, job};
use serde_json::json;

use crate::customer::current_customer;
use crate::models::product::Product;
use crate::product::card_family::is_listed_variant;
use crate::product::data::Loader;
use crate::product::types::is_saleable;
use crate::shop::mail::sender;
use crate::support::{core, routes, translator};

struct AlertTarget {
    available: bool,
    name: String,
    sku: String,
    slug: String,
}

async fn target(card_id: u32, variant_id: u32) -> laravel::Result<Option<AlertTarget>> {
    let Some(variant) = Product::find(variant_id).await? else {
        return Ok(None);
    };
    if variant.r#type != "simple" || variant.parent_id.unwrap_or(variant.id) != card_id {
        return Ok(None);
    }
    let mut loader = Loader::new();
    let data = loader.load_flat(&variant).await?;
    let parent = match variant.parent_id {
        Some(id) => {
            let Some(card) = Product::find(id).await? else {
                return Ok(None);
            };
            if card.r#type != "configurable" || !is_listed_variant(&data).await? {
                return Ok(None);
            }
            Some(loader.load_flat(&card).await?)
        }
        None => None,
    };
    let card = parent.as_ref().unwrap_or(&data);
    let Some(slug) = card.text("url_key").filter(|slug| !slug.is_empty()) else {
        return Ok(None);
    };
    if !card.flag("status") || !card.flag("visible_individually") || !card.is_available_in_channel(None) {
        return Ok(None);
    }
    Ok(Some(AlertTarget {
        available: is_saleable(&data),
        name: card.text("name").unwrap_or_else(|| card.product.sku.clone()),
        sku: variant.sku.clone(),
        slug,
    }))
}

fn channel_id() -> laravel::Result<u32> {
    let core = core::current();
    let channel = core.current_channel().ok_or_else(|| laravel::abort(404))?;
    if core.input("channel").is_some_and(|code| code != channel.code) {
        return Err(laravel::abort(404));
    }
    Ok(channel.id)
}

const SESSION_KEY: &str = "stock_alert_owner";
fn owner_token(session: &Session) -> String {
    session.get(SESSION_KEY).unwrap_or_else(|| {
        let token = laravel::str::random(48);
        session.put(SESSION_KEY, &token);
        token
    })
}

pub async fn show(Params((card, variant)): Params<(u32, u32)>, session: Session) -> laravel::Result<Response> {
    let channel = channel_id()?;
    target(card, variant).await?.ok_or_else(|| laravel::abort(404))?;
    let token = owner_token(&session);
    let customer = current_customer().await.map(|c| c.id);
    let subscribed: bool = db::query!(
        "SELECT EXISTS (
        SELECT 1 FROM product_stock_alerts
        WHERE product_id = {variant} AND channel_id = {channel}
          AND ((owner_token = {token} AND customer_id IS NULL) OR customer_id = {customer})
          AND (status = 'pending' OR (status = 'sending' AND updated_at >= CURRENT_TIMESTAMP - INTERVAL '15 minutes'))
    )"
    )
    .scalar()
    .await?
    .unwrap_or(false);
    Ok(Json(json!({"subscribed":subscribed})).into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct Subscription {
    #[validate(required, email, max_length(191))]
    pub email: String,
}

pub async fn store(
    Params((card, variant)): Params<(u32, u32)>,
    session: Session,
    Valid(form): Valid<Subscription>,
) -> laravel::Result<Response> {
    let email = form.email.trim().to_lowercase();
    let channel = channel_id()?;
    let product = target(card, variant).await?.ok_or_else(|| laravel::abort(404))?;
    if product.available {
        return Ok((StatusCode::CONFLICT, Json(json!({"available":true}))).into_response());
    }
    let customer = current_customer()
        .await
        .filter(|c| {
            c.is_verified
                && c.email
                    .as_deref()
                    .is_some_and(|s| s.trim().eq_ignore_ascii_case(&email))
        })
        .map(|c| c.id);
    let token = owner_token(&session);
    let locale = translator::locale();
    db::query!("INSERT INTO product_stock_alerts (product_id,channel_id,email,customer_id,owner_token,locale,status,created_at,updated_at)
        VALUES ({variant},{channel},{email},{customer},{token},{locale},'pending',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)
        ON CONFLICT (product_id,channel_id,email) DO UPDATE SET customer_id=EXCLUDED.customer_id,owner_token=EXCLUDED.owner_token,locale=EXCLUDED.locale,status='pending',updated_at=CURRENT_TIMESTAMP
        WHERE product_stock_alerts.status IN ('sent','cancelled','uncertain')
        OR (product_stock_alerts.status='sending' AND product_stock_alerts.updated_at < CURRENT_TIMESTAMP - INTERVAL '15 minutes')
        OR (product_stock_alerts.status='pending' AND product_stock_alerts.customer_id IS NULL AND EXCLUDED.customer_id IS NOT NULL)").statement().await?;
    Ok(Json(json!({"accepted":true})).into_response())
}

pub async fn destroy(Params((card, variant)): Params<(u32, u32)>, session: Session) -> laravel::Result<Response> {
    let channel = channel_id()?;
    target(card, variant).await?.ok_or_else(|| laravel::abort(404))?;
    let token = owner_token(&session);
    let customer = current_customer().await.map(|c| c.id);
    db::query!("UPDATE product_stock_alerts SET status='cancelled',updated_at=CURRENT_TIMESTAMP WHERE product_id={variant} AND channel_id={channel} AND status='pending' AND ((owner_token={token} AND customer_id IS NULL) OR customer_id={customer})").update().await?;
    show(Params((card, variant)), session).await
}

#[derive(Queueable)]
pub struct NotifyStockAlerts {
    pub product_id: u32,
}

#[job]
impl NotifyStockAlerts {
    async fn handle(self) -> laravel::Result<()> {
        notify(self.product_id).await
    }
}

pub async fn enqueue(products: Vec<u32>) -> laravel::Result<()> {
    if products.is_empty() {
        return Ok(());
    }
    let waiting: Vec<u32> = db::table("product_stock_alerts")
        .filter(db::col("product_id").is_in(products))
        .filter(db::col("status").eq("pending"))
        .distinct()
        .pluck("product_id")
        .await?;
    db::after_commit(move || async move {
        for product_id in waiting {
            queue::dispatch(NotifyStockAlerts { product_id }).await?;
        }
        Ok(())
    })
    .await
}

#[laravel::console::command("stock-alerts:check")]
async fn sweep() -> laravel::Result<()> {
    let ids: Vec<u32> =
        db::query!("SELECT DISTINCT product_id FROM product_stock_alerts WHERE status='pending' ORDER BY product_id")
            .select_as()
            .await?;
    for product_id in ids {
        queue::dispatch(NotifyStockAlerts { product_id }).await?;
    }
    Ok(())
}

#[derive(db::FromRow)]
struct WaitingAlert {
    id: u32,
    channel_id: u32,
    email: String,
    locale: String,
    owner_token: String,
}

pub struct StockAlertMessage {
    pub email: String,
    pub locale: String,
    pub name: String,
    pub sku: String,
    pub url: String,
}

impl Mailable for StockAlertMessage {
    fn build(&self) -> laravel::Result<Message> {
        let (subject, caption) = if self.locale == "pl" {
            ("Produkt znów dostępny", "Produkt jest już dostępny")
        } else {
            ("Back in stock", "Available again")
        };
        Ok(sender(Message::new())
            .to(Address::new(self.email.clone()))
            .subject(subject)
            .text(format!("{caption}: {}\nSKU: {}\n{}", self.name, self.sku, self.url)))
    }
}

pub async fn notify(variant: u32) -> laravel::Result<()> {
    let Some(product) = Product::find(variant).await? else {
        return Ok(());
    };
    let waiting = db::query!(
        "SELECT id, channel_id, email, locale, owner_token
        FROM product_stock_alerts WHERE product_id = {variant} AND status = 'pending'
        ORDER BY channel_id, locale, id"
    )
    .select_as::<WaitingAlert>()
    .await?;
    let core = core::load().await?;
    let previous = core.current_channel().map(|channel| channel.id);
    let locale = translator::locale();
    let mut error = None;
    for alert in waiting {
        let Some(channel) = core.channel_by_id(alert.channel_id) else {
            continue;
        };
        core.set_current_channel(channel.id);
        translator::set_locale(alert.locale.clone());
        let base = crate::sitemap::jobs::channel_base_url(channel);
        if let Err(failure) = deliver(product.parent_id.unwrap_or(variant), variant, &base, alert).await {
            error = Some(failure);
        }
    }
    if let Some(id) = previous {
        core.set_current_channel(id);
    }
    translator::set_locale(locale);
    error.map_or(Ok(()), Err)
}

async fn deliver(card: u32, variant: u32, base: &str, alert: WaitingAlert) -> laravel::Result<()> {
    let Some(product) = target(card, variant).await?.filter(|p| p.available) else {
        return Ok(());
    };
    let mut params = vec![
        product.slug.into(),
        routes::Param::Named("locale".into(), alert.locale.clone()),
    ];
    if card != variant {
        params.push(routes::Param::Named("selected_size".into(), variant.to_string()));
    }
    let path = routes::path("shop.product_or_category.index", params)?;
    let id = alert.id;
    let token = alert.owner_token;
    let claim = laravel::str::random(48);
    let claimed = db::query!("UPDATE product_stock_alerts SET status='sending',delivery_token={claim},updated_at=CURRENT_TIMESTAMP WHERE id={id} AND status='pending' AND owner_token={token}").update().await?;
    if claimed == 0 {
        return Ok(());
    }
    let sent = mail::send(StockAlertMessage {
        email: alert.email,
        locale: alert.locale,
        name: product.name,
        sku: product.sku,
        url: format!("{base}{path}"),
    })
    .await;
    let status = if sent.is_ok() { "sent" } else { "uncertain" };
    db::query!("UPDATE product_stock_alerts SET status={status},updated_at=CURRENT_TIMESTAMP WHERE id={id} AND status='sending' AND delivery_token={claim}").update().await?;
    sent.map(|_| ())
}
