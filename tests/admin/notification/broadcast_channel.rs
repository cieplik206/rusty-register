//! Port of `packages/Webkul/Admin/tests/Feature/Notification/BroadcastChannelTest.php`.

use app::models::customer::Customer;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::{admin_session, customer_session, form_fields, login_as_admin};

/// `config(['broadcasting.default' => 'pusher', ...])` with its key, secret and app id: the
/// application's own Pusher-protocol connection, Reverb, given the same credentials.
fn app_with_broadcaster() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_KEY", "test-key"),
            ("REVERB_APP_SECRET", "test-secret"),
            ("REVERB_APP_ID", "test-id"),
        ])
        .create()
}

/// `$this->payload`.
fn payload() -> Vec<(String, String)> {
    form_fields(json!({
        "channel_name": "private-admin.notifications",
        "socket_id": "1234.5678",
    }))
}

// Notification Channel

#[laravel::test(app = app_with_broadcaster)]
async fn should_refuse_a_guest_listening_to_the_admin_notification_channel(app: Application) -> laravel::Result<()> {
    app.post("/broadcasting/auth").form(payload()).await.assert_forbidden();
    Ok(())
}

#[laravel::test(app = app_with_broadcaster)]
async fn should_refuse_a_signed_in_customer_listening_to_the_admin_notification_channel(
    app: Application,
) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    app.post("/broadcasting/auth")
        .with_session(customer_session(customer.id))
        .form(payload())
        .await
        .assert_forbidden();
    Ok(())
}

#[laravel::test(app = app_with_broadcaster)]
async fn should_let_a_signed_in_admin_listen_to_the_admin_notification_channel(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post("/broadcasting/auth")
        .with_session(admin_session(&admin))
        .form(payload())
        .await
        .assert_ok()
        .assert_json_structure(json!(["auth"]));
    Ok(())
}
