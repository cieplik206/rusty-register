//! Port of `packages/Webkul/Admin/tests/Feature/Notification/BroadcastFailureTest.php`.
//!
//! Fail the Reverb HTTP request so the real listener handles a connection failure.

use std::fmt;
use std::sync::{Arc, Mutex};

use app::models::notification::Notification;
use app::notification::listeners::order;
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;
use tracing::field::{Field, Visit};
use tracing::instrument::WithSubscriber;
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

use crate::support::order::{OrderItemEntry, create_order};

fn app_with_unreachable_broadcaster() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_KEY", "test-key"),
            ("REVERB_APP_SECRET", "test-secret"),
            ("REVERB_APP_ID", "test-id"),
            ("REVERB_HOST", "reverb.test"),
            ("REVERB_PORT", "8080"),
            ("REVERB_SCHEME", "http"),
        ])
        .create()
}

async fn failed_broadcast(action: impl Future<Output = laravel::Result<()>>) -> laravel::Result<Vec<String>> {
    let http = client::fake().with("reverb.test:8080/apps/test-id/events*", client::failed_connection());
    let log = ErrorLog::default();

    // All four tests hit the same error! callsite. Whichever thread registers it first
    // must have an interested subscriber, otherwise tracing can cache Interest::never().
    action.with_subscriber(log.clone()).await?;

    http.assert_sent_count(1);
    Ok(log.messages())
}

#[derive(Clone, Default)]
struct ErrorLog {
    messages: Arc<Mutex<Vec<String>>>,
}

impl ErrorLog {
    fn messages(&self) -> Vec<String> {
        self.messages.lock().expect("the log is readable").clone()
    }
}

struct MessageVisitor(String);

impl Visit for MessageVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        } else {
            self.0.push_str(&format!(" {}={value:?}", field.name()));
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.0 = value.to_owned();
        } else {
            self.0.push_str(&format!(" {}={value}", field.name()));
        }
    }
}

impl Subscriber for ErrorLog {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        if *event.metadata().level() == Level::ERROR {
            let mut visitor = MessageVisitor(String::new());
            event.record(&mut visitor);
            self.messages.lock().expect("the log is writable").push(visitor.0);
        }
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

// Unreachable Broadcaster

#[laravel::test(app = app_with_unreachable_broadcaster)]
async fn should_still_record_the_notification_when_the_broadcaster_is_unreachable(
    _app: Application,
) -> laravel::Result<()> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    failed_broadcast(order::create_order(&order)).await?;

    assert!(
        Notification::query()
            .filter(Notification::order_id.eq(order.id))
            .exists()
            .await?
    );
    Ok(())
}

#[laravel::test(app = app_with_unreachable_broadcaster)]
async fn should_not_let_an_unreachable_broadcaster_fail_order_creation(_app: Application) -> laravel::Result<()> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    failed_broadcast(order::create_order(&order)).await?;
    Ok(())
}

#[laravel::test(app = app_with_unreachable_broadcaster)]
async fn should_not_let_an_unreachable_broadcaster_fail_an_order_status_update(
    _app: Application,
) -> laravel::Result<()> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    failed_broadcast(order::update_order(&order)).await?;
    Ok(())
}

#[laravel::test(app = app_with_unreachable_broadcaster)]
async fn should_log_the_reason_a_notification_was_not_broadcast(_app: Application) -> laravel::Result<()> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    let messages = failed_broadcast(order::update_order(&order)).await?;

    assert_eq!(messages.len(), 1, "expected one error to be logged, got {messages:?}");
    assert!(
        messages[0].contains("Notification Broadcast Failed: couldn't send the broadcast to Reverb"),
        "expected the error to give the reason the notification was not broadcast, got {:?}",
        messages[0]
    );
    Ok(())
}
