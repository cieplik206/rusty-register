//! The stored reservations. Whoever changes one takes its order first and the reservation after it.

use laravel::db;
use laravel::time::{SignedDuration, Timestamp};
use serde_json::{Value, json};

use super::{Authority, Draft, Event, Notice, Purchase, Reason, Receipt, Refused, Status, rfc3339};
use crate::models::checkout::Cart;
use crate::models::sales::{Order, OrderItem};
use crate::sales::{order_items, orders};

/// How long a granted reservation may wait for its order before it counts as left behind.
pub(super) const GRACE: SignedDuration = SignedDuration::from_secs(120);

#[derive(Clone, Debug, db::FromRow)]
pub struct Reservation {
    pub id: i64,
    pub reference: String,
    pub authority: String,
    pub cart_id: Option<u32>,
    pub channel_id: u32,
    pub order_id: Option<u32>,
    pub offer: String,
    pub purchase: Value,
    pub state: String,
    pub remote_id: Option<String>,
    pub version: Option<i64>,
    pub expires_at: Timestamp,
    pub tries: i32,
    pub refusal: Option<String>,
    pub review: Option<String>,
    pub last_error: Option<String>,
    pub abandoned_at: Option<Timestamp>,
    pub payment_started_at: Option<Timestamp>,
    pub closed_at: Option<Timestamp>,
    pub due_at: Option<Timestamp>,
    pub touched_at: Timestamp,
}

impl Reservation {
    pub(super) fn purchase(&self) -> laravel::Result<Purchase> {
        Ok(serde_json::from_value(self.purchase.clone())?)
    }

    /// Whether an order of this purchase may be created from it now.
    pub(super) fn grants(&self, draft: &Draft) -> laravel::Result<bool> {
        Ok(self.state == Status::Held.as_str()
            && self.order_id.is_none()
            && self.abandoned_at.is_none()
            && self.review.is_none()
            && self.in_term()
            && self.is_for(draft)?)
    }

    fn is_for(&self, draft: &Draft) -> laravel::Result<bool> {
        Ok(self.channel_id == draft.channel_id && self.offer == draft.offer && self.purchase()?.lines == draft.lines)
    }

    pub(super) fn in_term(&self) -> bool {
        self.expires_at > now()
    }
}

pub(super) fn now() -> Timestamp {
    laravel::now().timestamp()
}

pub(super) async fn find(id: i64) -> laravel::Result<Reservation> {
    db::query!("SELECT * FROM purchase_reservations WHERE id={id}")
        .select_one_as()
        .await?
        .ok_or_else(|| laravel::Error::msg("The reservation does not exist"))
}

pub(super) async fn of_reference(reference: &str) -> laravel::Result<Option<i64>> {
    db::query!("SELECT id FROM purchase_reservations WHERE reference={reference}")
        .scalar()
        .await
}

/// The reservation of the order, the newest state this shop knows.
pub(super) async fn of_order(order_id: u32) -> laravel::Result<Option<Reservation>> {
    db::query!("SELECT * FROM purchase_reservations WHERE order_id={order_id}")
        .select_one_as()
        .await
}

pub(super) async fn open_for_cart(cart_id: u32) -> laravel::Result<Option<Reservation>> {
    db::query!("SELECT * FROM purchase_reservations WHERE cart_id={cart_id} AND closed_at IS NULL FOR UPDATE")
        .select_one_as()
        .await
}

/// The reservation under lock, its order and stock locked before it.
pub(super) async fn lock(id: i64) -> laravel::Result<Reservation> {
    if let Some(order_id) = find(id).await?.order_id {
        orders::lock(order_id).await?;
    }
    db::query!("SELECT * FROM purchase_reservations WHERE id={id} FOR UPDATE")
        .select_one_as()
        .await?
        .ok_or_else(|| laravel::Error::msg("The reservation does not exist"))
}

/// What a purchase of the cart has to start from.
pub(super) enum Opening {
    /// The cart became an order meanwhile.
    Ordered,
    Ready(Box<Reservation>),
    /// An earlier try of this cart has to be settled before there can be another.
    Unsettled(i64),
}

/// The try at buying this cart, stored with its exact content before anybody is asked for it. The same
/// offer, sent twice or from two tabs, finds the same try.
pub(super) async fn open(authority: &dyn Authority, draft: &Draft) -> laravel::Result<Opening> {
    db::transaction(async |_| {
        let cart_id = draft.cart_id;
        let cart = Cart::query()
            .filter(Cart::id.eq(cart_id))
            .lock_for_update()
            .first()
            .await?;
        if cart.is_none()
            || Order::query()
                .filter(Order::cart_id.eq(cart_id as i32))
                .exists()
                .await?
        {
            return Ok(Opening::Ordered);
        }
        let now = now();
        if let Some(found) = open_for_cart(cart_id).await? {
            let id = found.id;
            if found.abandoned_at.is_none() && found.review.is_none() && found.in_term() && found.is_for(draft)? {
                let due = now + GRACE;
                db::query!(
                    "UPDATE purchase_reservations SET touched_at={now},due_at={due},updated_at={now} WHERE id={id}"
                )
                .statement()
                .await?;
                return Ok(Opening::Ready(Box::new(found)));
            }
            abandon(id).await?;
            return Ok(Opening::Unsettled(id));
        }

        let term = SignedDuration::try_from(authority.term())
            .map_err(|_| laravel::Error::msg("The reservation term is out of range"))?;
        // The authority counts in whole seconds, and a term rounded up could exceed what it grants.
        let expires_at = Timestamp::from_second((now + term).as_second())?;
        let reference = laravel::str::uuid().to_string();
        let purchase = Purchase {
            cart: reference.clone(),
            expires_at: rfc3339(expires_at),
            lines: draft.lines.clone(),
        };
        let purchase = serde_json::to_value(purchase)?;
        let (name, channel_id, offer, due) = (authority.name(), draft.channel_id, &draft.offer, now + GRACE);
        let id = db::query!(
            "INSERT INTO purchase_reservations(reference,authority,cart_id,channel_id,offer,purchase,expires_at,due_at,
                touched_at,created_at,updated_at)
            VALUES({reference},{name},{cart_id},{channel_id},{offer},{purchase},{expires_at},{due},{now},{now},{now})
            RETURNING id"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or_default();
        let lines: Vec<Value> = draft
            .lines
            .iter()
            .zip(&draft.parts)
            .flat_map(|(line, parts)| parts.iter().map(move |part| (line, part)))
            .enumerate()
            .map(|(position, (line, part))| {
                json!({"position": position + 1, "line": line.id, "product_id": part.product_id, "qty": part.qty})
            })
            .collect();
        let lines = Value::Array(lines);
        db::query!(
            "INSERT INTO purchase_reservation_lines(reservation_id,position,line,product_id,qty)
            SELECT {id},position,line,product_id,qty
            FROM jsonb_to_recordset({lines}) AS l(position integer,line text,product_id bigint,qty integer)"
        )
        .statement()
        .await?;
        Ok(Opening::Ready(Box::new(find(id).await?)))
    })
    .await
}

/// No order may be created from it any more, and its stock has to be given back.
pub(super) async fn abandon(id: i64) -> laravel::Result<()> {
    let now = now();
    db::query!(
        "UPDATE purchase_reservations SET abandoned_at=coalesce(abandoned_at,{now}),due_at='epoch',updated_at={now}
        WHERE id={id} AND order_id IS NULL AND closed_at IS NULL"
    )
    .statement()
    .await?;
    Ok(())
}

/// The same by the worker that settles it and says itself when to look again.
pub(super) async fn leave_behind(id: i64) -> laravel::Result<()> {
    let now = now();
    db::query!(
        "UPDATE purchase_reservations SET abandoned_at={now},updated_at={now}
        WHERE id={id} AND order_id IS NULL AND closed_at IS NULL AND abandoned_at IS NULL"
    )
    .statement()
    .await?;
    Ok(())
}

/// Counts the request before it leaves, so that a lost answer is known to be lost. `false` when the
/// reservation has its answer already.
pub(super) async fn count_try(id: i64) -> laravel::Result<bool> {
    Ok(db::query!(
        "UPDATE purchase_reservations SET tries=tries+1,unanswered=unanswered+1 WHERE id={id} AND state='requested'"
    )
    .update()
    .await?
        > 0)
}

pub(super) async fn link(id: i64, order_id: u32, links: &[(u32, u32)]) -> laravel::Result<()> {
    let rows: Vec<Value> = links
        .iter()
        .enumerate()
        .map(|(position, (item, stock))| json!({"position": position + 1, "item": item, "stock": stock}))
        .collect();
    let rows = Value::Array(rows);
    let linked = db::query!(
        "UPDATE purchase_reservation_lines l SET order_item_id=r.item,stock_item_id=r.stock
        FROM jsonb_to_recordset({rows}) AS r(position integer,item bigint,stock bigint)
        WHERE l.reservation_id={id} AND l.position=r.position"
    )
    .update()
    .await?;
    if linked != links.len() as u64 {
        return Err(Refused::new(Reason::Mismatch, "lines_changed").into());
    }
    let now = now();
    db::query!("UPDATE purchase_reservations SET order_id={order_id},due_at=expires_at,updated_at={now} WHERE id={id}")
        .statement()
        .await?;
    Ok(())
}

/// Stores what the authority answered. A late answer never replaces a newer one, and one that
/// contradicts what was asked is kept for somebody to look at.
pub(super) async fn apply(id: i64, receipt: &Receipt) -> laravel::Result<Reservation> {
    db::transaction(async |_| {
        let current = lock(id).await?;
        let ours = current.order_id.map(|order| format!("ord_{order}"));
        let status = receipt.status.as_str();
        let contradiction = if receipt.cart != current.reference
            || receipt.version < 1
            || receipt.expires_at != rfc3339(current.expires_at)
            || current.remote_id.as_ref().is_some_and(|remote| *remote != receipt.id)
            || (current.version == Some(receipt.version) && current.state != status)
        {
            Some("answer_mismatch")
        } else if receipt.status == Status::Confirmed && (ours.is_none() || receipt.order_id != ours) {
            Some("order_conflict")
        } else {
            None
        };
        if let Some(review) = contradiction {
            set_review(id, Some(review)).await?;
            return find(id).await;
        }
        if current.version.is_some_and(|version| version > receipt.version) {
            return Ok(current);
        }
        // What it says now agrees, so an earlier answer that did not is no longer in the way.
        if current.review.as_deref().is_some_and(is_contradiction) {
            set_review(id, None).await?;
        }
        if current.version == Some(receipt.version) {
            return find(id).await;
        }
        let now = now();
        let closed = receipt.status.is_final().then_some(now);
        let (remote, version) = (&receipt.id, receipt.version);
        db::query!(
            "UPDATE purchase_reservations SET state={status},remote_id={remote},version={version},last_error=NULL,
                closed_at=coalesce(closed_at,{closed}),updated_at={now} WHERE id={id}"
        )
        .statement()
        .await?;
        if matches!(receipt.status, Status::Released | Status::Expired)
            && let Some(order_id) = current.order_id
        {
            release(id, order_id).await?;
        }
        find(id).await
    })
    .await
}

/// The authority said something that cannot be true of this purchase. Nothing is sent until it is read again.
pub(super) fn is_contradiction(review: &str) -> bool {
    matches!(review, "answer_mismatch" | "order_conflict")
}

/// The authority sells these units to somebody else now, so the order must not keep them here. What
/// becomes of the order itself is not decided by this.
async fn release(id: i64, order_id: u32) -> laravel::Result<()> {
    let items: Vec<u32> =
        db::query!("SELECT stock_item_id FROM purchase_reservation_lines WHERE reservation_id={id} AND stock_item_id IS NOT NULL ORDER BY position")
            .select_as()
            .await?;
    for item in OrderItem::query()
        .filter(OrderItem::order_id.eq(order_id))
        .filter(OrderItem::id.is_in(items))
        .order_by(OrderItem::id)
        .get()
        .await?
    {
        let Some(held) = item.qty_reserved.filter(|held| *held > 0) else {
            continue;
        };
        order_items::release_all(&item, held).await?;
    }
    Ok(())
}

/// Whether the order still holds every unit that was reserved for it.
pub(super) async fn is_held_locally(id: i64) -> laravel::Result<bool> {
    Ok(db::query!(
        "SELECT coalesce(bool_and(coalesce(i.qty_reserved=l.qty AND i.product_id=l.product_id AND i.order_id=r.order_id,false)),false)
        FROM purchase_reservation_lines l JOIN purchase_reservations r ON r.id=l.reservation_id
        LEFT JOIN order_items i ON i.id=l.stock_item_id WHERE l.reservation_id={id}"
    )
    .scalar::<bool>()
    .await?
        == Some(true))
}

pub(super) async fn set_review(id: i64, review: Option<&str>) -> laravel::Result<()> {
    let now = now();
    db::query!(
        "UPDATE purchase_reservations SET review={review},updated_at={now}
        WHERE id={id} AND review IS DISTINCT FROM {review}"
    )
    .statement()
    .await?;
    Ok(())
}

/// The authority answered one request with no. That is its answer to the purchase once no other request,
/// from another tab or with a lost answer, is still open. Says whether it is.
pub(super) async fn refuse(id: i64, code: &str) -> laravel::Result<bool> {
    db::query!(
        "UPDATE purchase_reservations SET unanswered=greatest(unanswered-1,0) WHERE id={id} AND state='requested'"
    )
    .statement()
    .await?;
    let now = now();
    Ok(db::query!(
        "UPDATE purchase_reservations SET state='refused',refusal={code},closed_at={now},due_at=NULL,updated_at={now}
        WHERE id={id} AND state='requested' AND unanswered=0"
    )
    .update()
    .await?
        > 0)
}

/// The authority never granted it, holds nothing under its name and cannot grant it any more.
pub(super) async fn close_refused(id: i64, code: &str) -> laravel::Result<()> {
    let now = now();
    db::query!(
        "UPDATE purchase_reservations SET state='refused',refusal={code},closed_at={now},due_at=NULL,updated_at={now}
        WHERE id={id} AND state='requested'"
    )
    .statement()
    .await?;
    Ok(())
}

pub(super) async fn note_error(id: i64, error: &str) -> laravel::Result<()> {
    let error: String = error.chars().take(300).collect();
    db::query!("UPDATE purchase_reservations SET last_error={error} WHERE id={id}")
        .statement()
        .await?;
    Ok(())
}

pub(super) async fn start_payment(id: i64) -> laravel::Result<()> {
    let now = now();
    db::query!("UPDATE purchase_reservations SET payment_started_at={now} WHERE id={id}")
        .statement()
        .await?;
    Ok(())
}

/// A change the authority has been, or is about to be, told about.
#[derive(Clone, Debug, db::FromRow)]
pub(super) struct Sent {
    pub id: i64,
    pub reference: String,
    pub event: String,
    pub version: i64,
    pub order_reference: Option<String>,
    pub tries: i32,
}

impl Sent {
    pub(super) fn notice(&self) -> laravel::Result<Notice> {
        Ok(Notice {
            reference: self.reference.clone(),
            version: self.version,
            event: serde_json::from_value(json!(self.event))?,
            order_id: self.order_reference.clone(),
        })
    }
}

pub(super) async fn pending_event(id: i64) -> laravel::Result<Option<Sent>> {
    db::query!(
        "SELECT id,reference,event,version,order_reference,tries FROM purchase_reservation_events
        WHERE reservation_id={id} AND state='pending'"
    )
    .select_one_as()
    .await
}

/// The code with which the authority already refused this change of this version.
pub(super) async fn refused_event(id: i64, event: Event, version: i64) -> laravel::Result<Option<String>> {
    let event = event.as_str();
    db::query!(
        "SELECT coalesce(error,'refused') FROM purchase_reservation_events
        WHERE reservation_id={id} AND event={event} AND version={version} AND state='refused' ORDER BY id DESC LIMIT 1"
    )
    .scalar::<String>()
    .await
}

pub(super) async fn record_event(reservation: &Reservation, event: Event) -> laravel::Result<()> {
    let (id, reference, now) = (reservation.id, laravel::str::uuid().to_string(), now());
    let (event, version) = (event, reservation.version.unwrap_or_default());
    let order = reservation
        .order_id
        .filter(|_| event == Event::Confirm)
        .map(|order| format!("ord_{order}"));
    let event = event.as_str();
    db::query!(
        "INSERT INTO purchase_reservation_events(reservation_id,reference,event,version,order_reference,created_at)
        VALUES({id},{reference},{event},{version},{order},{now})"
    )
    .statement()
    .await?;
    Ok(())
}

pub(super) async fn count_event_try(id: i64) -> laravel::Result<()> {
    db::query!("UPDATE purchase_reservation_events SET tries=tries+1 WHERE id={id}")
        .statement()
        .await?;
    Ok(())
}

pub(super) async fn settle_event(id: i64, state: &str, error: Option<&str>) -> laravel::Result<()> {
    let now = now();
    db::query!(
        "UPDATE purchase_reservation_events SET state={state},error={error},settled_at={now} WHERE id={id} AND state='pending'"
    )
    .statement()
    .await?;
    Ok(())
}

/// Takes the next reservation that is due and keeps other workers away from it until `until`.
pub(super) async fn take_due(until: Timestamp) -> laravel::Result<Option<i64>> {
    let now = now();
    db::query!(
        "UPDATE purchase_reservations SET due_at={until} WHERE id=(
            SELECT id FROM purchase_reservations WHERE due_at<={now} ORDER BY due_at,id LIMIT 1 FOR UPDATE SKIP LOCKED
        ) RETURNING id"
    )
    .scalar::<i64>()
    .await
}

pub(super) async fn take(id: i64, until: Timestamp) -> laravel::Result<()> {
    db::query!("UPDATE purchase_reservations SET due_at={until} WHERE id={id}")
        .statement()
        .await?;
    Ok(())
}

/// When to look again. A payment or cancellation that arrived meanwhile asked for now, and keeps it.
pub(super) async fn give_back(id: i64, taken_until: Timestamp, due: Option<Timestamp>) -> laravel::Result<()> {
    db::query!("UPDATE purchase_reservations SET due_at={due} WHERE id={id} AND due_at={taken_until}")
        .statement()
        .await?;
    Ok(())
}

/// What the order is worth and what the shop holds of it.
#[derive(Debug, db::FromRow)]
pub(super) struct Balance {
    pub status: Option<String>,
    /// Exactly the order's total came in and nothing went back.
    pub exact: bool,
    pub received: bool,
    /// Something of it is still here.
    pub kept: bool,
    /// Not everything has left the warehouse yet.
    pub unshipped: bool,
}

pub(super) async fn balance(order_id: u32) -> laravel::Result<Balance> {
    db::query!(
        "SELECT o.status,coalesce(b.paid,0)=coalesce(o.grand_total,0) AND coalesce(b.paid,0)>0 AND coalesce(b.refunded,0)=0 AS exact,
            coalesce(b.paid,0)>0 AS received,coalesce(b.paid,0)>coalesce(b.refunded,0) AS kept,
            EXISTS(SELECT 1 FROM order_items i WHERE i.order_id=o.id AND i.parent_id IS NULL
                AND coalesce(i.qty_ordered,0)>coalesce(i.qty_shipped,0)) AS unshipped
        FROM orders o LEFT JOIN rr_order_balances b ON b.order_id=o.id WHERE o.id={order_id}"
    )
    .select_one_as()
    .await?
    .ok_or_else(|| laravel::abort(404))
}

/// The order's reservation as an integration reads it.
pub(super) async fn document(order_id: u32) -> laravel::Result<Value> {
    let Some(reservation) = of_order(order_id).await? else {
        return Ok(Value::Null);
    };
    let id = reservation.id;
    let lines = db::query!(
        "SELECT jsonb_agg(jsonb_build_object('id',line,'order_line_id','line_'||order_item_id,'stock_line_id','line_'||stock_item_id,
            'variant_id','var_'||product_id,'qty',qty) ORDER BY position)
        FROM purchase_reservation_lines WHERE reservation_id={id}"
    )
    .scalar::<Option<Value>>()
    .await?
    .flatten()
    .unwrap_or_else(|| json!([]));
    Ok(json!({
        "id": reservation.remote_id, "cart": reservation.reference, "version": reservation.version,
        "status": reservation.state, "expires_at": rfc3339(reservation.expires_at), "lines": lines,
    }))
}

/// A reservation somebody should know about.
#[derive(Debug, db::FromRow, serde::Serialize)]
pub struct Overdue {
    pub cart: String,
    pub id: Option<String>,
    pub order_id: Option<String>,
    pub state: String,
    pub expires_at: Timestamp,
    /// What has to be settled by a person.
    pub review: Option<String>,
    /// Why the last attempt at settling it did not finish.
    pub last_error: Option<String>,
    /// The change the authority has not answered yet.
    pub waiting_for: Option<String>,
}

/// Every reservation past its term that still holds stock, and every one that needs a person.
pub async fn overdue() -> laravel::Result<Vec<Overdue>> {
    let now = now();
    db::query!(
        "SELECT r.reference AS cart,r.remote_id AS id,'ord_'||r.order_id AS order_id,r.state,r.expires_at,r.review,r.last_error,
            e.event AS waiting_for
        FROM purchase_reservations r
        LEFT JOIN purchase_reservation_events e ON e.reservation_id=r.id AND e.state='pending'
        WHERE r.review IS NOT NULL OR (r.closed_at IS NULL AND r.state<>'confirmed' AND r.expires_at<={now})
            OR (e.id IS NOT NULL AND e.tries>3)
        ORDER BY r.expires_at,r.id"
    )
    .select_as()
    .await
}
