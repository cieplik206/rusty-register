//! Port of `packages/Webkul/Admin/tests/Feature/Notification/BroadcastFailureTest.php`.
//!
//! PHP registers a `failing` broadcaster whose every broadcast throws `The broadcaster is
//! unreachable.`. The Rust framework has no custom broadcasters, so the application broadcasts to a
//! Reverb server on a port nothing listens on instead.

use std::fmt;
use std::sync::{Arc, Mutex};

use app::models::notification::Notification;
use app::notification::listeners::order;
use laravel::testing::prelude::*;
use serde_json::json;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

use crate::support::order::{OrderItemEntry, create_order};

/// `Broadcast::extend('failing', ...)` with `broadcasting.default` set to it: every broadcast
/// fails because the broadcaster cannot be reached.
fn app_with_unreachable_broadcaster() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_KEY", "test-key"),
            ("REVERB_APP_SECRET", "test-secret"),
            ("REVERB_APP_ID", "test-id"),
            ("REVERB_HOST", "127.0.0.1"),
            ("REVERB_PORT", "9"),
            ("REVERB_SCHEME", "http"),
        ])
        .create()
}

/// The `error` messages logged while it is the thread's subscriber, for `Log::shouldReceive('error')`.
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

    order::create_order(&order).await?;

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

    order::create_order(&order).await?;
    Ok(())
}

#[laravel::test(app = app_with_unreachable_broadcaster)]
async fn should_not_let_an_unreachable_broadcaster_fail_an_order_status_update(
    _app: Application,
) -> laravel::Result<()> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    order::update_order(&order).await?;
    Ok(())
}

#[laravel::test(app = app_with_unreachable_broadcaster)]
async fn should_log_the_reason_a_notification_was_not_broadcast(_app: Application) -> laravel::Result<()> {
    let log = ErrorLog::default();
    let guard = tracing::dispatcher::set_default(&tracing::Dispatch::new(log.clone()));
    // A parallel test can hit the same `error!` call site first, with no subscriber that wants it,
    // and cache "never" for it while this subscriber is still being registered.
    tracing::callsite::rebuild_interest_cache();

    order::update_order(&create_order(json!({}), vec![OrderItemEntry::default()], None).await?).await?;

    drop(guard);

    let messages = log.messages();
    assert_eq!(messages.len(), 1, "expected one error to be logged, got {messages:?}");
    assert!(
        messages[0].contains("Notification Broadcast Failed"),
        "expected the error to give the reason the notification was not broadcast, got {:?}",
        messages[0]
    );
    Ok(())
}
