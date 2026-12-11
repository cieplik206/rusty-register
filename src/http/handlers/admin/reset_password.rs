//! Port of `Webkul\Admin\Http\Controllers\User\ResetPasswordController`.

use laravel::db::{self, Values, col};
use laravel::hash;
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidationError};
use serde_json::json;

use crate::events::{PasswordReset, PasswordResetUser};
use crate::http::auth::admin as auth;
use crate::models::user::Admin;
use crate::support::core::sessions;
use crate::support::{core, routes, translator};
use crate::user::passwords;

/// `admin.reset_password.create`: the form for the token the emailed link carries.
pub async fn create(Params(token): Params<String>) -> laravel::Result<Page> {
    let email = core::current().input("email");

    Ok(crate::admin_ui::page(
        "admin.users.reset-password.create",
        json!({ "token": token, "email": email }),
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[validate(required, email)]
    email: String,
    #[validate(required, confirmed, min_length(6))]
    password: String,
}

/// `admin.reset_password.store`. As in PHP, a failed validation is caught with every other
/// exception and flashed as an error.
pub async fn store(session: Session, request: Request) -> laravel::Result<Redirect> {
    let form = match request.validate::<ResetPassword>().await {
        Ok(form) => form,
        Err(ValidationError::Invalid(errors)) => {
            session.flash("error", summary(&errors));

            return Ok(Redirect::back());
        }
        Err(ValidationError::Failed(error)) => {
            session.flash("error", error.to_string());

            return Ok(Redirect::back());
        }
    };

    let admin = match passwords::reset(&form.email, &form.token).await? {
        Ok(admin) => admin,
        Err(status) => {
            let mut errors = InvalidInput::new();
            errors.add("email", translator::trans(status.key(), &[]));

            return Ok(Redirect::back().with_input(&request).with_errors(errors));
        }
    };

    reset_admin_password(&session, &admin, &form.password).await?;
    passwords::delete_token(&admin).await?;

    routes::redirect("admin.dashboard.index")
}

/// `resetPassword($admin, $password)`: stores the new password with a new remember token, signs
/// the admin out everywhere else and in here.
async fn reset_admin_password(session: &Session, admin: &Admin, password: &str) -> laravel::Result<()> {
    db::table("admins")
        .filter(col("id").eq(admin.id))
        .update(
            Values::new()
                .set("password", hash::make(password).await?.into_string())
                .set("remember_token", laravel::str::random(60))
                .set("updated_at", laravel::now()),
        )
        .await?;

    sessions::forget("admin", u64::from(admin.id), None).await?;

    PasswordReset {
        user: PasswordResetUser::Admin(Admin::find_or_fail(admin.id).await?),
    }
    .dispatch()
    .await?;

    auth::login(session, admin)
}

/// `ValidationException::summarize()`: the first message, and how many more there are.
fn summary(errors: &InvalidInput) -> String {
    let messages: Vec<&String> = errors.errors().values().flatten().collect();

    let Some(first) = messages.first() else {
        return translator::trans("The given data was invalid.", &[]);
    };

    match messages.len() - 1 {
        0 => (*first).clone(),
        1 => format!("{first} (and 1 more error)"),
        more => format!("{first} (and {more} more errors)"),
    }
}
