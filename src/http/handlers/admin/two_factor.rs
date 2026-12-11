//! Port of `Webkul\Admin\Http\Controllers\User\TwoFactorController`.

use laravel::crypt;
use laravel::db::{self, Values, col};
use laravel::mail;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::admin::mail::BackupCodesNotification;
use crate::http::auth::admin as auth;
use crate::models::user::Admin;
use crate::support::core::config::display;
use crate::support::core::repositories::fill;
use crate::support::{routes, translator};
use crate::user::two_factor;

/// The session key holding the admin a session passed two factor verification as.
const PASSED_FOR: &str = "two_factor_passed_for";

/// `response()->json(['message' => trans('admin::app.errors.401.title')], 401)`.
fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "message": translator::trans("admin::app.errors.401.title", &[]) })),
    )
        .into_response()
}

/// `admin.two_factor.setup`: the QR code of the admin's secret, made on first use.
pub async fn setup(session: Session) -> laravel::Result<Response> {
    let Some(admin) = auth::user(&session).await? else {
        return Ok(unauthorized());
    };

    if admin.two_factor_enabled && admin.two_factor_secret.is_some() && !has_passed_two_factor(&session, &admin) {
        return Ok(unauthorized());
    }

    match qr_code_of(&admin).await {
        Ok(qr_code) => Ok(Json(qr_code).into_response()),
        Err(error) => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": error.to_string() })),
        )
            .into_response()),
    }
}

/// The admin's secret, generated and stored encrypted when they have none, as a QR code.
async fn qr_code_of(admin: &Admin) -> laravel::Result<Value> {
    let secret = match &admin.two_factor_secret {
        Some(stored) => crypt::decrypt::<String>(stored)?,
        None => {
            let secret = two_factor::generate_secret_key();

            save(admin, Values::new().set("two_factor_secret", crypt::encrypt(&secret)?)).await?;

            secret
        }
    };

    two_factor::generate_qr_code(&admin.email, &secret)
}

#[laravel::input]
#[validate(anyone)]
pub struct TwoFactorCode {
    #[validate(required, digits(6))]
    code: String,
}

/// `admin.two_factor.enable`: two factor authentication goes on once the admin proves their app
/// holds the secret. The backup codes are shown as well as emailed, so a failed delivery is only
/// reported.
pub async fn enable(session: Session, Valid(form): Valid<TwoFactorCode>) -> laravel::Result<Response> {
    let admin = auth::user(&session).await?.or_abort(401)?;

    let secret = crypt::decrypt::<String>(admin.two_factor_secret.as_deref().unwrap_or_default())?;

    let Some(window) = two_factor::verify_qr_code(&secret, &form.code, admin.two_factor_last_used_window) else {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "errors": { "code": [translator::trans("admin::app.account.messages.invalid-code", &[])] },
            })),
        )
            .into_response());
    };

    save(
        &admin,
        Values::new()
            .set("two_factor_last_used_window", window)
            .set("two_factor_enabled", true)
            .set("two_factor_verified_at", laravel::now()),
    )
    .await?;

    session.put(PASSED_FOR, admin.id);

    let backup_codes = two_factor::generate_backup_codes(8);
    let hashed = two_factor::hash_backup_codes(&backup_codes).await?;

    save(&admin, Values::new().set("two_factor_backup_codes", json!(hashed))).await?;

    let admin = Admin::find_or_fail(admin.id).await?;

    let notification = BackupCodesNotification {
        admin,
        backup_codes: backup_codes.clone(),
    };

    if let Err(error) = mail::queue(notification).await {
        laravel::report(error);
    }

    Ok(Json(json!({
        "message": translator::trans("admin::app.account.messages.enabled-success", &[]),
        "backup_codes": backup_codes,
    }))
    .into_response())
}

/// `admin.two_factor.disable`: only a session that passed verification may turn it off.
pub async fn disable(session: Session) -> laravel::Result<Response> {
    let Some(admin) = auth::user(&session).await? else {
        return Ok(unauthorized());
    };

    if admin.two_factor_enabled && !has_passed_two_factor(&session, &admin) {
        return Ok(unauthorized());
    }

    let mut values = Values::new();
    if let Value::Object(columns) = two_factor::disable_values() {
        for (column, value) in &columns {
            values = fill::set(values, column, value);
        }
    }
    save(&admin, values).await?;

    Ok(Json(json!({
        "message": translator::trans("admin::app.account.messages.disabled-success", &[]),
    }))
    .into_response())
}

/// `admin.two_factor.verify.form`.
pub async fn show_verify_form(session: Session) -> laravel::Result<Response> {
    let admin = auth::user(&session).await?;

    if let Some(redirect) = pending_verification_redirect(&session, admin.as_ref())? {
        return Ok(redirect.into_response());
    }

    Ok(crate::admin_ui::page("admin.account.verify", ()).into_response())
}

/// `admin.two_factor.verify.store`: a current code of the admin's app, or one of their backup
/// codes, which is spent.
pub async fn verify_two_factor_code(session: Session, request: Request) -> laravel::Result<Redirect> {
    let admin = auth::user(&session).await?;

    if let Some(redirect) = pending_verification_redirect(&session, admin.as_ref())? {
        return Ok(redirect);
    }

    let admin = admin.or_abort(401)?;
    let form = request.validate::<TwoFactorCode>().await?;

    let secret = crypt::decrypt::<String>(admin.two_factor_secret.as_deref().unwrap_or_default())?;

    if let Some(window) = two_factor::verify_qr_code(&secret, &form.code, admin.two_factor_last_used_window) {
        save(&admin, Values::new().set("two_factor_last_used_window", window)).await?;

        return handle_successful_verification(&session, &admin);
    }

    let backup_codes: Vec<String> = admin
        .two_factor_backup_codes
        .as_ref()
        .and_then(Value::as_array)
        .map(|codes| codes.iter().map(display).collect())
        .unwrap_or_default();

    if let Some(remaining) = two_factor::verify_backup_code(&backup_codes, &form.code).await {
        save(&admin, Values::new().set("two_factor_backup_codes", json!(remaining))).await?;

        return handle_successful_verification(&session, &admin);
    }

    let mut errors = InvalidInput::new();
    errors.add(
        "code",
        translator::trans("admin::app.account.messages.invalid-code", &[]),
    );

    Ok(Redirect::back().with_errors(errors))
}

/// `hasPassedTwoFactor($admin)`: this session passed verification as the admin.
fn has_passed_two_factor(session: &Session, admin: &Admin) -> bool {
    let passed = match session.get::<Value>(PASSED_FOR) {
        Some(Value::Number(number)) => number.as_u64(),
        Some(Value::String(text)) => text.parse::<u64>().ok(),
        _ => None,
    };

    passed.unwrap_or_default() == u64::from(admin.id)
}

/// `pendingVerificationRedirect($admin)`: where a caller with no verification left to do goes.
fn pending_verification_redirect(session: &Session, admin: Option<&Admin>) -> laravel::Result<Option<Redirect>> {
    let Some(admin) = admin else {
        return Ok(Some(routes::redirect("admin.session.create")?));
    };

    if !admin.two_factor_enabled || admin.two_factor_secret.is_none() || has_passed_two_factor(session, admin) {
        return Ok(Some(routes::redirect("admin.dashboard.index")?));
    }

    Ok(None)
}

/// `handleSuccessfulVerification()`.
fn handle_successful_verification(session: &Session, admin: &Admin) -> laravel::Result<Redirect> {
    session.put(PASSED_FOR, admin.id);
    session.flash(
        "success",
        translator::trans("admin::app.account.messages.verified-success", &[]),
    );

    match session.pull::<String>("url.intended") {
        Some(url) => Ok(Redirect::to(url)),
        None => routes::redirect("admin.dashboard.index"),
    }
}

/// `$admin->forceFill($values)->save()`.
async fn save(admin: &Admin, values: Values) -> laravel::Result<()> {
    db::table("admins")
        .filter(col("id").eq(admin.id))
        .update(values.set("updated_at", laravel::now()))
        .await?;

    Ok(())
}
