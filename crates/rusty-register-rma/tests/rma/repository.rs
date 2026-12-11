//! What a return request may still do, and the reasons a resolution offers.

use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;
use rusty_register_rma::default_rma_resolution::{CANCEL_ITEMS, RETURN};
use rusty_register_rma::enums::DefaultRmaStatus;
use rusty_register_rma::models::{RMA, RMAReason, RMAReasonResolution};
use rusty_register_rma::repository::{
    ReopenSettings, can_cancel_rma, can_close_rma, can_reopen_rma, is_rma_expired, reasons_by_resolution_type,
};

use crate::support;

const OPEN: [DefaultRmaStatus; 4] = [
    DefaultRmaStatus::Pending,
    DefaultRmaStatus::Accept,
    DefaultRmaStatus::Awaiting,
    DefaultRmaStatus::DispatchedPackage,
];

const SETTLED: [DefaultRmaStatus; 5] = [
    DefaultRmaStatus::ReceivedPackage,
    DefaultRmaStatus::Solved,
    DefaultRmaStatus::Declined,
    DefaultRmaStatus::ItemCanceled,
    DefaultRmaStatus::Canceled,
];

/// An item with a return period never asks for the store's default.
async fn unread_default() -> laravel::Result<i64> {
    panic!("the item has a return period of its own")
}

#[test]
fn should_let_a_request_be_canceled_only_from_a_status_still_open() {
    for status in OPEN {
        assert!(can_cancel_rma(Some(status.value())), "{status:?}");
    }

    for status in SETTLED {
        assert!(!can_cancel_rma(Some(status.value())), "{status:?}");
    }

    assert!(!can_cancel_rma(None));
    assert!(!can_cancel_rma(Some(0)));
}

#[laravel::test(app = support::create)]
async fn should_let_an_open_request_be_closed_unless_its_order_is_canceled_or_closed(
    _app: Application,
) -> laravel::Result<()> {
    for (order_status, closable) in [
        ("processing", true),
        ("completed", true),
        ("canceled", false),
        ("closed", false),
    ] {
        let order_id = support::order(order_status).await?;
        let rma = support::rma(order_id, DefaultRmaStatus::Pending).await?;

        assert_eq!(
            can_close_rma(&rma).await?,
            closable,
            "a request on an order that is {order_status}"
        );
    }

    let order_id = support::order("completed").await?;
    let solved = support::rma(order_id, DefaultRmaStatus::Solved).await?;
    assert!(!can_close_rma(&solved).await?, "a solved request");
    Ok(())
}

#[laravel::test(app = support::create)]
async fn should_reopen_a_canceled_or_declined_request_only_while_the_store_takes_new_ones(
    _app: Application,
) -> laravel::Result<()> {
    let order_id = support::order("completed").await?;
    let canceled = support::rma(order_id, DefaultRmaStatus::Canceled).await?;
    let declined = support::rma(order_id, DefaultRmaStatus::Declined).await?;
    let pending = support::rma(order_id, DefaultRmaStatus::Pending).await?;

    let for_canceled = ReopenSettings {
        cancelled_requests: true,
        declined_requests: false,
    };
    let for_declined = ReopenSettings {
        cancelled_requests: false,
        declined_requests: true,
    };
    let reopens = |rma: &RMA, settings| can_reopen_rma(rma, settings);

    assert!(reopens(&canceled, for_canceled));
    assert!(!reopens(&canceled, for_declined));
    assert!(reopens(&declined, for_declined));
    assert!(!reopens(&declined, for_canceled));
    assert!(!reopens(&pending, for_canceled));
    assert!(!reopens(&pending, for_declined));
    Ok(())
}

#[laravel::test(app = support::create)]
async fn should_expire_a_return_request_once_its_items_return_period_has_passed_on_the_application_clock(
    app: Application,
) -> laravel::Result<()> {
    let ordered_at = civil::date(2026, 3, 1).at(10, 0, 0, 0).in_tz("Asia/Kolkata")?;
    app.travel_to(ordered_at.clone());

    let order_id = support::order("completed").await?;
    let order_item_id = support::order_item(order_id, 1, Some(7)).await?;
    let rma = support::rma(order_id, DefaultRmaStatus::Pending).await?;
    support::rma_item(&rma, order_item_id, 1).await?;

    app.travel_to(ordered_at.plus(7.days()).minus(1.second()));
    assert!(
        !is_rma_expired(&rma, unread_default).await?,
        "a second before the period ends"
    );

    app.travel_to(ordered_at.plus(7.days()).plus(1.second()));
    assert!(
        is_rma_expired(&rma, unread_default).await?,
        "a second after the period ends"
    );
    Ok(())
}

#[laravel::test(app = support::create)]
async fn should_expire_a_request_for_an_item_without_a_return_period_after_the_stores_default_days(
    app: Application,
) -> laravel::Result<()> {
    let filed_at = civil::date(2026, 3, 1).at(10, 0, 0, 0).in_tz("Asia/Kolkata")?;
    app.travel_to(filed_at.clone());

    let order_id = support::order("completed").await?;
    let order_item_id = support::order_item(order_id, 1, None).await?;
    let rma = support::rma(order_id, DefaultRmaStatus::Pending).await?;
    support::rma_item(&rma, order_item_id, 1).await?;

    app.travel_to(filed_at.plus(30.days()).minus(1.second()));
    assert!(
        !is_rma_expired(&rma, async || Ok(30)).await?,
        "a second before the default days end"
    );

    app.travel_to(filed_at.plus(30.days()).plus(1.second()));
    assert!(
        is_rma_expired(&rma, async || Ok(30)).await?,
        "a second after the default days end"
    );
    Ok(())
}

#[laravel::test(app = support::create)]
async fn should_offer_the_enabled_reasons_of_a_resolution(_app: Application) -> laravel::Result<()> {
    let damaged = create!(RMAReason {
        title: "Damaged".to_owned(),
        status: Some(true),
    })
    .await?;
    let disabled = create!(RMAReason {
        title: "No longer offered".to_owned(),
        status: Some(false),
    })
    .await?;
    let ordered_by_mistake = create!(RMAReason {
        title: "Ordered by mistake".to_owned(),
        status: Some(true),
    })
    .await?;

    for (reason, resolution_type) in [
        (&damaged, RETURN),
        (&disabled, RETURN),
        (&ordered_by_mistake, CANCEL_ITEMS),
    ] {
        create!(RMAReasonResolution {
            rma_reason_id: reason.id,
            resolution_type: resolution_type.to_owned(),
        })
        .await?;
    }

    let offered: Vec<u32> = reasons_by_resolution_type(RETURN)
        .await?
        .into_iter()
        .map(|reason| reason.id)
        .collect();

    assert!(offered.contains(&damaged.id), "an enabled reason of the resolution");
    assert!(!offered.contains(&disabled.id), "a disabled reason");
    assert!(
        !offered.contains(&ordered_by_mistake.id),
        "a reason of another resolution"
    );
    Ok(())
}
