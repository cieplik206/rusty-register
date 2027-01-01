//! Physical stock reported by the external system that owns it. REST counts change one item against its
//! revision. This takes many levels at once, and both leave the same movements and revisions behind.

use std::collections::{BTreeMap, BTreeSet};

use laravel::{db, time::Timestamp};
use serde_json::{Value, json};

use crate::models::product::Product;
use crate::product::{indexers::InventoryIndexer, types};
use crate::sales::lock_stock;

/// What a stock system reports for one SKU.
#[derive(Clone, Debug)]
pub struct Level {
    pub sku: String,
    /// Units physically present, those reserved by open orders included.
    pub qty: i32,
    /// The system's own version of this level, which grows with every change it makes.
    pub version: Option<i64>,
    /// The `source_item` revision the level was computed from.
    pub item_revision: Option<i64>,
    /// The revision of what the report's channel can sell that the level was computed from. It moves
    /// with every reservation and sale hold, when no unit does.
    pub availability_revision: Option<i64>,
}

/// Where the levels come from.
#[derive(Clone, Debug)]
pub struct Report<'a> {
    pub system: &'a str,
    /// Names the delivery in the stock movements.
    pub reference: &'a str,
    pub inventory_source: u32,
    /// The channel whose `availability_revision` the levels refer to.
    pub channel: Option<u32>,
    /// When the system sent the levels. It orders the levels that have no version.
    pub sent_at: Timestamp,
}

/// Why a level was not written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    UnknownSku,
    NotStocked,
    /// A newer level, or a later sale or count, is already in the shop.
    Stale,
    /// The same version came before with another quantity.
    VersionConflict,
    /// The system has sent versions for this item, so a level without one cannot be ordered.
    VersionRequired,
    /// The item is not at the revision the level was computed from.
    ItemChanged,
    /// What the channel can sell is not at the revision the level was computed from.
    AvailabilityChanged,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::UnknownSku => "unknown_sku",
            Self::NotStocked => "not_stocked",
            Self::Stale => "stale",
            Self::VersionConflict => "version_conflict",
            Self::VersionRequired => "version_required",
            Self::ItemChanged => "item_changed",
            Self::AvailabilityChanged => "availability_changed",
        }
    }
}

/// An item as the shop holds it after the delivery.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Item {
    pub product_id: u32,
    pub qty: i32,
    pub revision: i64,
    /// The revision of what the report's channel can sell, when the report names one.
    pub availability_revision: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub sku: String,
    pub item: Option<Item>,
    /// Whether the quantity changed. A confirmed, equal level leaves it false.
    pub changed: bool,
    pub refusal: Option<Refusal>,
}

struct Stored {
    item: Item,
    version: Option<(bool, i64, i32)>,
    moved_at: Option<Timestamp>,
}

/// Takes the levels in one transaction, each on its own merits. Reservations are never touched: the
/// salable quantity is the new level less what open orders hold.
pub async fn report(from: &Report<'_>, levels: &[Level]) -> laravel::Result<Vec<Outcome>> {
    db::transaction(async |_| take(from, levels).await).await
}

async fn take(from: &Report<'_>, levels: &[Level]) -> laravel::Result<Vec<Outcome>> {
    let products: BTreeMap<String, Product> = Product::query()
        .filter(Product::sku.is_in(levels.iter().map(|l| l.sku.clone()).collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .map(|product| (product.sku.clone(), product))
        .collect();
    let stocked = |product: &&Product| types::is_stockable(&product.r#type) && !types::is_composite(&product.r#type);
    let ids: Vec<u32> = products.values().filter(stocked).map(|p| p.id).collect();
    let stored = lock(from, ids).await?;

    let mut outcomes = Vec::with_capacity(levels.len());
    let mut versions = Vec::new();
    let mut changes = Vec::new();
    for level in levels {
        let product = products.get(&level.sku);
        let known = product.filter(stocked).and_then(|p| stored.get(&p.id));
        let refusal = match (product, known) {
            (None, _) => Some(Refusal::UnknownSku),
            (_, None) => Some(Refusal::NotStocked),
            (_, Some(known)) => refuse(from, level, known),
        };
        let changed = refusal.is_none() && known.is_some_and(|k| k.item.qty != level.qty);
        if let (None, Some(known)) = (refusal, known) {
            let id = known.item.product_id;
            let (exact, version) = order_of(from, level);
            versions.push(json!({"product_id":id,"exact":exact,"version":version,"qty":level.qty}));
            if changed {
                changes.push(json!({"product_id":id,"qty":level.qty}));
            }
        }
        outcomes.push(Outcome {
            sku: level.sku.clone(),
            item: known.map(|k| k.item),
            changed,
            refusal,
        });
    }
    remember(from, Value::Array(versions)).await?;
    if changes.is_empty() {
        return Ok(outcomes);
    }

    let written = write(from, Value::Array(changes)).await?;
    for outcome in outcomes.iter_mut().filter(|o| o.changed) {
        if let Some(item) = &mut outcome.item {
            *item = written[&item.product_id];
        }
    }
    let affected = products
        .values()
        .filter(|p| written.contains_key(&p.id))
        .flat_map(|p| [Some(p.id), p.parent_id])
        .flatten()
        .collect::<BTreeSet<_>>();
    let affected = Product::query()
        .filter(Product::id.is_in(affected.into_iter().collect::<Vec<_>>()))
        .get()
        .await?;
    InventoryIndexer.reindex_rows(&affected).await?;
    Ok(outcomes)
}

fn order_of(from: &Report<'_>, level: &Level) -> (bool, i64) {
    level
        .version
        .map_or((false, from.sent_at.as_second()), |version| (true, version))
}

fn refuse(from: &Report<'_>, level: &Level, known: &Stored) -> Option<Refusal> {
    let (exact, version) = order_of(from, level);
    if let Some((was_exact, newest, qty)) = known.version {
        if was_exact && !exact {
            return Some(Refusal::VersionRequired);
        }
        if was_exact == exact && version <= newest {
            return match version == newest {
                // Delivered before. A sale since then may have lowered the stock, so it is not written again.
                true if qty == level.qty => (known.item.qty != qty).then_some(Refusal::Stale),
                true => Some(Refusal::VersionConflict),
                false => Some(Refusal::Stale),
            };
        }
    }
    if level.availability_revision.is_some() && level.availability_revision != known.item.availability_revision {
        // A change of the item moves both, and it is the one the older clients know.
        return Some(match level.item_revision {
            Some(revision) if revision != known.item.revision => Refusal::ItemChanged,
            _ => Refusal::AvailabilityChanged,
        });
    }
    match level.item_revision {
        Some(revision) => (revision != known.item.revision).then_some(Refusal::ItemChanged),
        // Without that proof a level sent before the last local movement does not know about it.
        None => known
            .moved_at
            .is_some_and(|at| at.as_second() > from.sent_at.as_second())
            .then_some(Refusal::Stale),
    }
}

/// Locks the items in the order every other stock writer uses, creating the missing ones empty.
async fn lock(from: &Report<'_>, mut ids: Vec<u32>) -> laravel::Result<BTreeMap<u32, Stored>> {
    ids.sort_unstable();
    let (source, system, list) = (from.inventory_source, from.system, json!(ids));
    db::query!(
        "INSERT INTO product_inventories(product_id,inventory_source_id,vendor_id,qty)
        SELECT value::bigint,{source},0,0 FROM jsonb_array_elements_text({list}) ORDER BY 1
        ON CONFLICT(product_id,inventory_source_id,vendor_id) DO NOTHING"
    )
    .statement()
    .await?;
    lock_stock(ids.clone()).await?;
    // A sale hold takes no stock lock, so the revision itself is locked too, after the stock as everywhere.
    let pools = match from.channel {
        Some(channel) => lock_availability(channel, ids).await?,
        None => BTreeMap::new(),
    };
    let own = actor(system);
    let rows = db::query!(
        "SELECT i.product_id,i.qty,coalesce(r.revision,1) AS revision,v.exact,v.version,v.qty AS delivered,
        (SELECT max(m.created_at) FROM rr_api_movements m WHERE m.item_id=i.id AND m.actor IS DISTINCT FROM {own}) AS moved_at
        FROM product_inventories i
        LEFT JOIN LATERAL (SELECT max(revision) AS revision FROM rr_api_versions WHERE kind='source_item' AND resource_id=i.id) r ON true
        LEFT JOIN stock_level_versions v ON v.product_id=i.product_id AND v.inventory_source_id=i.inventory_source_id AND v.system={system}
        WHERE i.inventory_source_id={source} AND i.vendor_id=0
        AND i.product_id IN (SELECT value::bigint FROM jsonb_array_elements_text({list}))"
    )
    .select()
    .await?;
    rows.into_iter()
        .map(|row| {
            let product_id = row.try_get("product_id")?;
            let version = match row.try_get::<Option<bool>>("exact")? {
                Some(exact) => Some((exact, row.try_get("version")?, row.try_get("delivered")?)),
                None => None,
            };
            let item = Item {
                product_id,
                qty: row.try_get("qty")?,
                revision: row.try_get("revision")?,
                availability_revision: pools.get(&product_id).copied(),
            };
            Ok((
                product_id,
                Stored {
                    item,
                    version,
                    moved_at: row.try_get("moved_at")?,
                },
            ))
        })
        .collect()
}

async fn lock_availability(channel: u32, ids: Vec<u32>) -> laravel::Result<BTreeMap<u32, i64>> {
    let list = json!(ids);
    db::query!(
        "INSERT INTO rr_api_versions(kind,resource_id,channel_id,revision)
        SELECT 'availability',value::bigint,{channel},1 FROM jsonb_array_elements_text({list}) ORDER BY 2
        ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;
    availability(channel, &list, true).await
}

async fn availability(channel: u32, ids: &Value, lock: bool) -> laravel::Result<BTreeMap<u32, i64>> {
    let rows = if lock {
        db::query!(
            "SELECT resource_id,revision FROM rr_api_versions WHERE kind='availability' AND channel_id={channel}
            AND resource_id IN (SELECT value::bigint FROM jsonb_array_elements_text({ids})) ORDER BY resource_id FOR UPDATE"
        )
        .select()
        .await?
    } else {
        db::query!(
            "SELECT resource_id,revision FROM rr_api_versions WHERE kind='availability' AND channel_id={channel}
            AND resource_id IN (SELECT value::bigint FROM jsonb_array_elements_text({ids}))"
        )
        .select()
        .await?
    };
    rows.into_iter()
        .map(|row| Ok((row.try_get("resource_id")?, row.try_get("revision")?)))
        .collect()
}

fn actor(system: &str) -> String {
    format!("stock:{system}")
}

async fn remember(from: &Report<'_>, versions: Value) -> laravel::Result<()> {
    let (source, system) = (from.inventory_source, from.system);
    db::query!(
        "INSERT INTO stock_level_versions(product_id,inventory_source_id,system,exact,version,qty)
        SELECT product_id,{source},{system},exact,version,qty
        FROM jsonb_to_recordset({versions}) AS v(product_id bigint,exact boolean,version bigint,qty integer)
        ON CONFLICT(product_id,inventory_source_id,system) DO UPDATE
        SET exact=EXCLUDED.exact,version=EXCLUDED.version,qty=EXCLUDED.qty,reported_at=now()"
    )
    .statement()
    .await?;
    Ok(())
}

async fn write(from: &Report<'_>, changes: Value) -> laravel::Result<BTreeMap<u32, Item>> {
    let (source, own, reference) = (from.inventory_source, actor(from.system), from.reference);
    db::query!("SELECT set_config('rr.api_actor',{own},true),set_config('rr.api_reference',{reference},true)")
        .statement()
        .await?;
    db::query!(
        "UPDATE product_inventories i SET qty=c.qty
        FROM jsonb_to_recordset({changes}) AS c(product_id bigint,qty integer)
        WHERE i.product_id=c.product_id AND i.inventory_source_id={source} AND i.vendor_id=0"
    )
    .statement()
    .await?;
    // Whatever else this transaction changes is not the stock system's doing.
    db::query!("SELECT set_config('rr.api_actor','',true),set_config('rr.api_reference','',true)")
        .statement()
        .await?;
    let pools = match (from.channel, changes.as_array()) {
        (Some(channel), Some(items)) => {
            let ids = items.iter().map(|item| item["product_id"].clone()).collect();
            availability(channel, &Value::Array(ids), false).await?
        }
        _ => BTreeMap::new(),
    };
    db::query!(
        "SELECT i.product_id,i.qty,coalesce((SELECT max(revision) FROM rr_api_versions WHERE kind='source_item' AND resource_id=i.id),1) AS revision
        FROM product_inventories i JOIN jsonb_to_recordset({changes}) AS c(product_id bigint,qty integer) USING(product_id)
        WHERE i.inventory_source_id={source} AND i.vendor_id=0"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| {
        let product_id = row.try_get("product_id")?;
        let item = Item {
            product_id,
            qty: row.try_get("qty")?,
            revision: row.try_get("revision")?,
            availability_revision: pools.get(&product_id).copied(),
        };
        Ok((product_id, item))
    })
    .collect()
}
