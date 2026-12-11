//! Port of `packages/Webkul/Sales/src/Repositories/DownloadableLinkPurchasedRepository.php`.

use laravel::db;
use laravel::model::{create, update};
use serde_json::Value;

use crate::models::product::{ProductDownloadableLink, ProductDownloadableLinkTranslation};
use crate::models::sales::{DownloadableLinkPurchased, InvoiceItem, Order, OrderItem};
use crate::support::translator;

/// Port of `Webkul\Sales\Repositories\DownloadableLinkPurchasedRepository::saveLinks`: grants the
/// customer a purchased link for each of the downloadable item's `additional.links` that belongs
/// to the item's own product.
pub async fn save_links(order_item: &OrderItem) -> laravel::Result<()> {
    let Some(links) = downloadable_links(order_item) else {
        return Ok(());
    };

    let customer_id = match order_item.order_id {
        Some(order_id) => Order::find_or_fail(order_id).await?.customer_id,
        None => None,
    };

    for link_id in links {
        let Some(link_id) = link_id_of(&link_id) else {
            continue;
        };

        let Some(link) = ProductDownloadableLink::query()
            .filter(ProductDownloadableLink::id.eq(link_id))
            .filter(ProductDownloadableLink::product_id.eq(order_item.product_id.unwrap_or_default()))
            .first()
            .await?
        else {
            continue;
        };

        create!(DownloadableLinkPurchased {
            name: link_title(&link).await?,
            product_name: order_item.name.clone(),
            url: link.url.clone(),
            file: link.file.clone(),
            file_name: link.file_name.clone(),
            r#type: link.r#type.clone(),
            download_bought: link.downloads * order_item.qty_ordered.unwrap_or(0),
            status: "pending",
            customer_id: customer_id.unwrap_or_default(),
            order_id: order_item.order_id.unwrap_or_default(),
            order_item_id: order_item.id,
        })
        .await?;
    }

    Ok(())
}

/// `isValidDownloadableProduct($orderItem)`: the `additional.links` of a downloadable item.
fn downloadable_links(order_item: &OrderItem) -> Option<Vec<Value>> {
    if !order_item
        .r#type
        .as_deref()
        .unwrap_or_default()
        .to_lowercase()
        .contains("downloadable")
    {
        return None;
    }

    match order_item.additional.as_ref()?.get("links")? {
        Value::Null => None,
        Value::Array(links) => Some(links.clone()),
        Value::Object(links) => Some(links.values().cloned().collect()),
        link => Some(vec![link.clone()]),
    }
}

fn link_id_of(value: &Value) -> Option<u32> {
    match value {
        Value::Number(number) => number.as_u64().and_then(|id| u32::try_from(id).ok()),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// `$productDownloadableLink->title`: its translation in the current locale, else the fallback
/// locale.
async fn link_title(link: &ProductDownloadableLink) -> laravel::Result<Option<String>> {
    let translations = ProductDownloadableLinkTranslation::query()
        .filter(ProductDownloadableLinkTranslation::product_downloadable_link_id.eq(link.id))
        .get()
        .await?;

    let title_in = |locale: &str| {
        translations
            .iter()
            .find(|translation| translation.locale == locale)
            .map(|translation| translation.title.clone())
    };

    Ok(title_in(&translator::locale())
        .or_else(|| title_in(&translator::fallback_locale()))
        .flatten())
}

/// Port of `Webkul\Sales\Repositories\DownloadableLinkPurchasedRepository::consumeDownload`: spends
/// one of the purchased link's downloads under a row lock, `false` when the link is gone or has
/// no download left that its invoiced quantity entitles.
pub async fn consume_download(id: u32) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some(mut purchased_link) = DownloadableLinkPurchased::query()
            .filter(DownloadableLinkPurchased::id.eq(id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(false);
        };

        if !has_unlimited_downloads(&purchased_link) {
            if f64::from(purchased_link.download_used) >= invoiced_downloads(&purchased_link).await? {
                return Ok(false);
            }

            if remaining_downloads(&purchased_link) <= 0 {
                return Ok(false);
            }
        }

        update!(purchased_link { download_used += 1 }).await?;

        if !has_unlimited_downloads(&purchased_link) && remaining_downloads(&purchased_link) <= 0 {
            update!(purchased_link { status: "expired" }).await?;
        }

        Ok(true)
    })
    .await
}

/// `hasUnlimitedDownloads`: a link bought with no download allowance has no limit.
fn has_unlimited_downloads(purchased_link: &DownloadableLinkPurchased) -> bool {
    purchased_link.download_bought == 0
}

/// `getRevokedDownloads`: what a revoked link gives up, whatever it had not spent.
fn revoked_downloads(purchased_link: &DownloadableLinkPurchased) -> i32 {
    if has_unlimited_downloads(purchased_link) {
        return 0;
    }

    (purchased_link.download_bought - purchased_link.download_used).max(0)
}

/// `getInvoicedDownloads`: the downloads the invoiced quantity of the link's own ordered item
/// entitles the customer to.
async fn invoiced_downloads(purchased_link: &DownloadableLinkPurchased) -> laravel::Result<f64> {
    let Some(order_item) = OrderItem::find(purchased_link.order_item_id).await? else {
        return Ok(0.0);
    };

    let qty_ordered = order_item.qty_ordered.unwrap_or(0);

    if qty_ordered == 0 {
        return Ok(0.0);
    }

    let invoiced_qty: i64 = InvoiceItem::query()
        .filter(InvoiceItem::order_item_id.eq(order_item.id))
        .get()
        .await?
        .iter()
        .map(|invoice_item| i64::from(invoice_item.qty.unwrap_or(0)))
        .sum();

    Ok(invoiced_qty as f64 * (f64::from(purchased_link.download_bought) / f64::from(qty_ordered)))
}

/// `getRemainingDownloads`.
fn remaining_downloads(purchased_link: &DownloadableLinkPurchased) -> i32 {
    purchased_link.download_bought - (purchased_link.download_used + purchased_link.download_canceled)
}

/// Port of `Webkul\Sales\Repositories\DownloadableLinkPurchasedRepository::updateStatus`: moves the
/// links bought with the order item to the status, giving up their unspent downloads when they
/// expire.
pub async fn update_status(order_item: &OrderItem, status: &str) -> laravel::Result<()> {
    let purchased_links = DownloadableLinkPurchased::query()
        .filter(DownloadableLinkPurchased::order_item_id.eq(order_item.id))
        .order_by(DownloadableLinkPurchased::id)
        .get()
        .await?;

    for mut purchased_link in purchased_links {
        if status != "expired" {
            update!(purchased_link { status: status }).await?;

            continue;
        }

        let download_canceled = revoked_downloads(&purchased_link);

        update!(purchased_link {
            status: status,
            download_canceled: download_canceled,
        })
        .await?;
    }

    Ok(())
}
