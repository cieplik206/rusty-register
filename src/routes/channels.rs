//! `Webkul\Admin\Routes\channels.php`.

use laravel::broadcast::Channels;
use laravel::prelude::*;

use crate::http::auth::admin;

/// The panel's broadcast channels. `POST /broadcasting/auth` is one route, so the application
/// registers them next to its own: `routing.channels(...)` adds that route on every call.
pub fn routes(channel: &mut Channels) {
    // Admin notifications reach the panel over this channel, so only a signed in admin may listen,
    // the same audience the notification endpoints already serve.
    channel.private("admin.notifications", notifications);
}

/// The `admin` guard's user, as `['guards' => ['admin']]` authenticates the subscription.
async fn notifications(session: Session) -> laravel::Result<bool> {
    admin::check(&session).await
}
