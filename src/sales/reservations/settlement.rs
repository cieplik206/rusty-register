//! The requests to the authority. None is made inside a transaction: what is about to be asked is
//! stored first, and repeated word for word until there is an answer.

use std::sync::Arc;

use laravel::db;
use laravel::prelude::*;
use laravel::task;
use laravel::time::{SignedDuration, Timestamp};

use super::store::{self, GRACE, Opening, Reservation, Sent};
use super::{Authority, Draft, Event, Failure, Reason, Receipt, Refused, Status, authority, covering};
use crate::models::sales::Order;
use crate::payment::gateways::{self, Exposure};

/// How long a worker keeps a reservation to itself, longer than all its requests together.
const LEASE: SignedDuration = SignedDuration::from_mins(5);
/// How often a confirmed reservation is read again, as the warehouse moves it on by itself.
const REFRESH: SignedDuration = SignedDuration::from_mins(15);
/// A payment that was allowed this long ago has reached the operator, or never will.
const STARTING: SignedDuration = SignedDuration::from_mins(5);
/// An authority whose clock is a little behind would refuse to let a reservation expire on the second.
const MARGIN: SignedDuration = SignedDuration::from_secs(30);
const TRIES: u32 = 3;

/// The reservation of the draft, granted now or earlier. `None` when the cart became an order.
pub(super) async fn acquire(draft: &Draft) -> laravel::Result<Option<i64>> {
    let Some(authority) = covering(draft.channel_id).await? else {
        return Err(Refused::new(Reason::Unavailable, "authority_missing").into());
    };
    for _ in 0..2 {
        let reservation = match store::open(authority.as_ref(), draft).await? {
            Opening::Ordered => return Ok(None),
            Opening::Ready(reservation) => *reservation,
            Opening::Unsettled(id) => {
                settle_now(id, false).await?;
                if store::find(id).await?.closed_at.is_none() {
                    return Err(Refused::new(Reason::Settling, "earlier_try_unsettled").into());
                }
                continue;
            }
        };
        let reservation = if reservation.state == "requested" {
            request(&authority, &reservation, TRIES).await?
        } else {
            reservation
        };
        return match reservation.state.as_str() {
            "held" if reservation.review.is_none() => Ok(Some(reservation.id)),
            "refused" => {
                let code = reservation.refusal.unwrap_or_default();
                Err(Refused::new(Reason::of(&code), code).into())
            }
            _ => Err(Refused::new(Reason::Unavailable, "no_proof_of_reservation").into()),
        };
    }
    Err(Refused::new(Reason::Settling, "earlier_try_unsettled").into())
}

/// Sends the stored purchase, the same one every time, and stores the answer.
async fn request(
    authority: &Arc<dyn Authority>,
    reservation: &Reservation,
    tries: u32,
) -> laravel::Result<Reservation> {
    let id = reservation.id;
    let purchase = reservation.purchase()?;
    for attempt in 0..tries {
        pause(attempt).await;
        if !store::count_try(id).await? {
            break;
        }
        match authority.reserve(&purchase).await {
            Ok(receipt) => return store::apply(id, &receipt).await,
            Err(Failure::Unknown(error)) => store::note_error(id, &error).await?,
            // Something else is kept under this name, so looking it up by the name proves nothing.
            Err(Failure::Refused(code)) if code == "cart_conflict" => store::note_error(id, &code).await?,
            Err(Failure::Refused(code)) => {
                if store::refuse(id, &code).await? {
                    break;
                }
                // Another request has no answer, and may have been, or may still be, carried out.
                match authority.find_by_cart(&purchase.cart).await {
                    Ok(receipt) => return store::apply(id, &receipt).await,
                    Err(Failure::Refused(answer)) if answer == "hold_not_found" && !reservation.in_term() => {
                        store::close_refused(id, &code).await?;
                        break;
                    }
                    Err(Failure::Refused(error) | Failure::Unknown(error)) => store::note_error(id, &error).await?,
                }
            }
        }
    }
    store::find(id).await
}

async fn pause(attempt: u32) {
    if attempt > 0 {
        task::sleep((i64::from(attempt) * 300).milliseconds()).await;
    }
}

/// Whether a payment package may ask for money now.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Payment {
    Allowed,
    /// The order is paid, so nothing more may be taken and there is nothing to protect.
    Settled,
    /// Why not, as a stable code.
    Blocked(&'static str),
}

/// Asks the authority whether the order's stock is still held, right before a payment package does
/// anything that lets the customer pay. Call it outside a transaction. An authority that does not
/// answer blocks the payment.
pub async fn authorize_payment(order_id: u32) -> laravel::Result<Payment> {
    let Some(reservation) = store::of_order(order_id).await? else {
        return Ok(match Order::find_or_fail(order_id).await?.channel_id {
            Some(channel) if super::covers(channel).await? => {
                if store::balance(order_id).await?.exact {
                    Payment::Settled
                } else {
                    Payment::Blocked("reservation_missing")
                }
            }
            _ => Payment::Allowed,
        });
    };
    if let Some(answer) = settled_or_closed(order_id).await? {
        return Ok(answer);
    }
    let Some(authority) = named(&reservation.authority) else {
        return Ok(Payment::Blocked("authority_missing"));
    };
    let Some(remote) = reservation.remote_id.as_deref() else {
        return Ok(Payment::Blocked("reservation_missing"));
    };
    let id = reservation.id;
    match read(&authority, remote).await {
        Ok(receipt) => store::apply(id, &receipt).await?,
        Err(error) => {
            store::note_error(id, &error).await?;
            return Ok(Payment::Blocked("authority_unavailable"));
        }
    };
    // Under the lock that `decide` takes, so either it sees that a payment has started, or this sees
    // that the reservation is being given back.
    db::transaction(async |_| {
        let current = store::lock(id).await?;
        if let Some(answer) = settled_or_closed(order_id).await? {
            return Ok(answer);
        }
        Ok(if current.review.is_some() {
            Payment::Blocked("reservation_review")
        } else if current.state != Status::Held.as_str() {
            Payment::Blocked("reservation_not_held")
        } else if !store::is_held_locally(id).await? {
            Payment::Blocked("local_reservation_differs")
        } else if store::pending_event(id).await?.is_some() {
            Payment::Blocked("reservation_changing")
        } else if !current.in_term() {
            Payment::Blocked("reservation_expired")
        } else {
            store::start_payment(id).await?;
            Payment::Allowed
        })
    })
    .await
}

/// What the order itself says about another payment.
async fn settled_or_closed(order_id: u32) -> laravel::Result<Option<Payment>> {
    let balance = store::balance(order_id).await?;
    Ok(if balance.exact {
        Some(Payment::Settled)
    } else if balance.received {
        Some(Payment::Blocked("payment_mismatch"))
    } else if matches!(balance.status.as_deref(), Some("canceled" | "closed" | "fraud")) {
        Some(Payment::Blocked("order_closed"))
    } else {
        None
    })
}

/// Whether [`authorize_payment`] ever allowed it, so money for the order may be here or on its way.
pub async fn was_payable(order_id: u32) -> laravel::Result<bool> {
    match store::of_order(order_id).await? {
        Some(reservation) => Ok(reservation.payment_started_at.is_some()),
        None => match Order::find_or_fail(order_id).await?.channel_id {
            Some(channel) if super::covers(channel).await? => Ok(store::balance(order_id).await?.received),
            _ => Ok(true),
        },
    }
}

async fn read(authority: &Arc<dyn Authority>, remote: &str) -> Result<Receipt, String> {
    let mut last = String::new();
    for attempt in 0..TRIES {
        pause(attempt).await;
        match authority.find(remote).await {
            Ok(receipt) => return Ok(receipt),
            Err(Failure::Refused(code)) => return Err(code),
            Err(Failure::Unknown(error)) => last = error,
        }
    }
    Err(last)
}

fn named(name: &str) -> Option<Arc<dyn Authority>> {
    authority().filter(|authority| authority.name() == name)
}

/// Settles up to `limit` reservations that are due. Returns how many it looked at.
pub async fn reconcile_due(limit: u32) -> laravel::Result<u32> {
    let mut handled = 0;
    for _ in 0..limit {
        let taken = store::now() + LEASE;
        let Some(id) = store::take_due(taken).await? else {
            break;
        };
        if let Err(error) = settle_and_give_back(id, taken, false).await {
            tracing::error!(reservation = id, "The reservation could not be settled: {error}");
        }
        handled += 1;
    }
    Ok(handled)
}

/// Settles the order's reservation now instead of in the next run.
pub async fn reconcile(order_id: u32) -> laravel::Result<()> {
    match store::of_order(order_id).await? {
        Some(reservation) => settle_now(reservation.id, true).await,
        None => Ok(()),
    }
}

/// The same for a reservation no order came of, by the `cart` the authority knows it under.
pub async fn reconcile_cart(reference: &str) -> laravel::Result<()> {
    match store::of_reference(reference).await? {
        Some(id) => settle_now(id, true).await,
        None => Ok(()),
    }
}

async fn settle_now(id: i64, asked: bool) -> laravel::Result<()> {
    let taken = store::now() + LEASE;
    store::take(id, taken).await?;
    settle_and_give_back(id, taken, asked).await
}

async fn settle_and_give_back(id: i64, taken: Timestamp, asked: bool) -> laravel::Result<()> {
    match settle(id, asked).await {
        Ok(due) => store::give_back(id, taken, due).await,
        Err(error) => {
            store::note_error(id, &error.to_string()).await?;
            store::give_back(id, taken, Some(store::now() + SignedDuration::from_mins(1))).await?;
            Err(error)
        }
    }
}

fn retry_after(tries: i32) -> Option<Timestamp> {
    Some(store::now() + SignedDuration::from_secs((30_i64 << tries.clamp(0, 4)).min(300)))
}

/// Brings the reservation as far as it can get now. Returns when to look again. Somebody who `asked`
/// for it may have changed the reservation at the authority, or removed what made it refuse.
async fn settle(id: i64, asked: bool) -> laravel::Result<Option<Timestamp>> {
    let mut reservation = store::find(id).await?;
    let Some(authority) = named(&reservation.authority) else {
        store::note_error(id, "authority_missing").await?;
        return Ok(retry_after(4));
    };
    if reservation.state == "requested" {
        // Nobody waits for the answer of a request this old, but it may have taken stock.
        if reservation.abandoned_at.is_none() && reservation.touched_at + GRACE > store::now() {
            return Ok(Some(reservation.touched_at + GRACE));
        }
        store::leave_behind(id).await?;
        reservation = request(&authority, &reservation, 1).await?;
        if reservation.state == "requested" {
            return Ok(retry_after(reservation.tries));
        }
    }
    if let Some(event) = store::pending_event(id).await?
        && !deliver(&authority, &reservation, &event).await?
    {
        return Ok(retry_after(event.tries));
    }
    reservation = store::find(id).await?;
    // A person settles a review or an open payment at the authority, and a confirmed reservation
    // moves there by itself.
    let moves = match reservation.state.as_str() {
        "confirmed" => true,
        "held" => asked || !reservation.in_term(),
        _ => false,
    };
    if (moves || reservation.review.is_some())
        && let Some(remote) = reservation.remote_id.as_deref()
    {
        match read(&authority, remote).await {
            Ok(receipt) => {
                store::apply(id, &receipt).await?;
            }
            Err(error) => {
                store::note_error(id, &error).await?;
                return Ok(retry_after(4));
            }
        }
    }
    let mut again = asked;
    for _ in 0..3 {
        match decide(id, again).await? {
            Next::Wait(due) => return Ok(due),
            Next::Send(event) => {
                if !deliver(&authority, &store::find(id).await?, &event).await? {
                    return Ok(retry_after(event.tries));
                }
                // Whoever asked gets one more try, and its refusal counts like any other.
                again = false;
            }
        }
    }
    Ok(retry_after(1))
}

/// Tells the authority. Says whether it answered, whatever the answer was.
async fn deliver(authority: &Arc<dyn Authority>, reservation: &Reservation, event: &Sent) -> laravel::Result<bool> {
    let id = reservation.id;
    let Some(remote) = reservation.remote_id.as_deref() else {
        return Err(laravel::Error::msg("The reservation has no identifier"));
    };
    store::count_event_try(event.id).await?;
    match authority.notify(remote, &event.notice()?).await {
        Ok(receipt) => {
            store::apply(id, &receipt).await?;
            store::settle_event(event.id, "done", None).await?;
            Ok(true)
        }
        Err(Failure::Refused(code)) if !matches!(code.as_str(), "unauthorized" | "forbidden") => {
            // The state moved on without us, so what it asks for now is decided again. Until it has
            // been read, the same notice is the only one that may be repeated.
            match read(authority, remote).await {
                Ok(receipt) => {
                    store::apply(id, &receipt).await?;
                }
                Err(error) => {
                    store::note_error(id, &error).await?;
                    return Ok(false);
                }
            }
            let outcome = if code == "stale_hold_version" {
                "superseded"
            } else {
                "refused"
            };
            store::settle_event(event.id, outcome, Some(&code)).await?;
            Ok(true)
        }
        Err(Failure::Refused(error) | Failure::Unknown(error)) => {
            store::note_error(id, &error).await?;
            Ok(false)
        }
    }
}

enum Next {
    Wait(Option<Timestamp>),
    Send(Sent),
}

enum Verdict {
    Wait(Option<Timestamp>),
    /// A person has to settle it. Nothing is sent meanwhile.
    Review(&'static str),
    Tell(Event),
}

/// What the order and its payments ask for, decided and stored in one transaction.
async fn decide(id: i64, again: bool) -> laravel::Result<Next> {
    db::transaction(async |_| {
        let reservation = store::lock(id).await?;
        // Somebody else stored a change while this worker was asking.
        if let Some(event) = store::pending_event(id).await? {
            return Ok(Next::Send(event));
        }
        if reservation.review.as_deref().is_some_and(store::is_contradiction) {
            return Ok(Next::Wait(None));
        }
        let verdict = match reservation.order_id {
            Some(order_id) => verdict(&reservation, order_id).await?,
            None => without_order(&reservation).await?,
        };
        match verdict {
            Verdict::Wait(due) => {
                store::set_review(id, None).await?;
                Ok(Next::Wait(due))
            }
            Verdict::Review(reason) => {
                store::set_review(id, Some(reason)).await?;
                Ok(Next::Wait(None))
            }
            Verdict::Tell(event) => {
                let version = reservation.version.unwrap_or_default();
                if !again && let Some(code) = store::refused_event(id, event, version).await? {
                    store::set_review(id, Some(&code)).await?;
                    return Ok(Next::Wait(None));
                }
                store::set_review(id, None).await?;
                store::record_event(&reservation, event).await?;
                match store::pending_event(id).await? {
                    Some(event) => Ok(Next::Send(event)),
                    None => Err(laravel::Error::msg("The event was not stored")),
                }
            }
        }
    })
    .await
}

async fn without_order(reservation: &Reservation) -> laravel::Result<Verdict> {
    if reservation.state != Status::Held.as_str() {
        return Ok(Verdict::Wait(None));
    }
    let now = store::now();
    if reservation.abandoned_at.is_none() && reservation.touched_at + GRACE > now {
        return Ok(Verdict::Wait(Some(reservation.touched_at + GRACE)));
    }
    store::leave_behind(reservation.id).await?;
    Ok(if reservation.in_term() {
        Verdict::Tell(Event::Cancel)
    } else if reservation.expires_at + MARGIN > now {
        Verdict::Wait(Some(reservation.expires_at + MARGIN))
    } else {
        Verdict::Tell(Event::Expire)
    })
}

async fn verdict(reservation: &Reservation, order_id: u32) -> laravel::Result<Verdict> {
    let balance = store::balance(order_id).await?;
    let dead = matches!(balance.status.as_deref(), Some("canceled" | "closed"));
    match reservation.state.as_str() {
        "held" if balance.kept => Ok(if dead {
            Verdict::Review("paid_after_cancellation")
        } else if !balance.exact {
            Verdict::Review("payment_mismatch")
        } else if !store::is_held_locally(reservation.id).await? {
            Verdict::Review("local_reservation_differs")
        } else {
            Verdict::Tell(Event::Confirm)
        }),
        "held" => unpaid(reservation, order_id, dead, balance.received).await,
        "confirmed" => Ok(if dead && !balance.kept && balance.unshipped {
            Verdict::Tell(Event::Cancel)
        } else if !dead && !balance.exact && balance.unshipped {
            Verdict::Review("payment_mismatch")
        } else if dead && balance.kept && balance.unshipped {
            Verdict::Review("paid_after_cancellation")
        } else {
            Verdict::Wait(Some(store::now() + REFRESH))
        }),
        // The stock may have been sold to somebody else since, so nobody decides this by itself.
        "released" | "expired" if balance.kept => Ok(Verdict::Review("payment_after_expiry")),
        _ => Ok(Verdict::Wait(None)),
    }
}

/// No money is here. The stock may only go back once none can arrive either.
async fn unpaid(reservation: &Reservation, order_id: u32, dead: bool, refunded: bool) -> laravel::Result<Verdict> {
    let now = store::now();
    if !dead && reservation.expires_at + MARGIN > now {
        return Ok(Verdict::Wait(Some(reservation.expires_at + MARGIN)));
    }
    let exposure = match gateways::exposure(order_id).await? {
        // Earlier attempts say nothing about the one that was allowed just now.
        Exposure::Untouched | Exposure::Closed | Exposure::Rejected
            if reservation.payment_started_at.is_some_and(|at| at + STARTING > now) =>
        {
            Exposure::Unknown
        }
        Exposure::Paid if refunded => Exposure::Closed,
        exposure => exposure,
    };
    Ok(match exposure {
        // The package kept the money of a cancelled order apart, so the balance cannot show it.
        Exposure::Paid if dead => Verdict::Review("paid_after_cancellation"),
        Exposure::Unknown | Exposure::Open | Exposure::Paid => {
            store::note_error(reservation.id, "payment_outcome_unknown").await?;
            Verdict::Wait(Some(now + SignedDuration::from_mins(1)))
        }
        Exposure::Rejected if dead => Verdict::Tell(Event::Reject),
        _ if dead => Verdict::Tell(Event::Cancel),
        _ => Verdict::Tell(Event::Expire),
    })
}
