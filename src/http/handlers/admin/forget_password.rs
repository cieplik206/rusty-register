//! Port of `Webkul\Admin\Http\Controllers\User\ForgetPasswordController`.

use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::auth::admin as auth;
use crate::support::{core, routes, translator};
use crate::user::passwords;

/// `admin.forget_password.create`.
pub async fn create(session: Session) -> laravel::Result<Response> {
    if auth::check(&session).await? {
        return Ok(routes::redirect("admin.dashboard.index")?.into_response());
    }

    let previous = core::current().request().previous_url.clone();
    let intended = match previous {
        Some(previous) if routes::is_panel_url(&previous) => previous,
        _ => routes::url("admin.dashboard.index", vec![])?,
    };
    session.put("url.intended", intended);

    Ok(crate::admin_ui::page("admin.users.forget-password.create", ()).into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct ForgetPassword {
    #[validate(required, email)]
    email: String,
}

/// `admin.forget_password.store`: the same answer whether or not an admin has the email, and the
/// mail server's own error kept from the admin.
pub async fn store(session: Session, form: ValidRequest<ForgetPassword>) -> laravel::Result<Redirect> {
    match passwords::send_reset_link(&form.email).await {
        Ok(_) => {
            session.flash(
                "success",
                translator::trans("admin::app.users.forget-password.create.reset-link-sent", &[]),
            );

            routes::redirect("admin.forget_password.create")
        }
        Err(error) => {
            tracing::error!("{error}");

            session.flash(
                "error",
                translator::trans("admin::app.users.forget-password.create.reset-link-failed", &[]),
            );

            Ok(Redirect::back())
        }
    }
}
