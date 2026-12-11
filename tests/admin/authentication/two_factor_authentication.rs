//! Port of `packages/Webkul/Admin/tests/Feature/Authentication/TwoFactorAuthenticationTest.php`.

use app::admin::mail::BackupCodesNotification;
use app::models::user::Admin;
use app::support::translator::trans;
use app::user::two_factor;
use laravel::mail::{self, MailFake};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::{crypt, hash};
use serde_json::Value;

use super::app_with_failing_mail_server;
use crate::support::{admin_session, form_fields, login_as_admin, route};

/// `twoFactorSecretFor()`: give an admin a fresh secret, the state the setup step leaves behind,
/// and return it.
async fn two_factor_secret_for(admin: &mut Admin) -> laravel::Result<String> {
    let secret = two_factor::generate_secret_key();

    update!(admin {
        two_factor_secret: Some(crypt::encrypt(&secret)?)
    })
    .await?;

    Ok(secret)
}

/// `enableTwoFactorFor()`: turn two factor authentication on for an admin with the given backup
/// codes, and return its secret.
async fn enable_two_factor_for(admin: &mut Admin, backup_codes: &[&str]) -> laravel::Result<String> {
    let secret = two_factor::generate_secret_key();

    let mut hashed = Vec::new();
    for code in backup_codes {
        hashed.push(hash::make(code).await?.into_string());
    }

    update!(admin {
        two_factor_secret: Some(crypt::encrypt(&secret)?),
        two_factor_enabled: true,
        two_factor_backup_codes: Some(json!(hashed)),
        two_factor_verified_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(secret)
}

/// `enableTwoFactorFor($admin)` with its default backup codes.
async fn enable_two_factor(admin: &mut Admin) -> laravel::Result<String> {
    enable_two_factor_for(admin, &["670089", "569097"]).await
}

/// `currentOtp()`: the one time password an authenticator app shows right now for a secret.
fn current_otp(secret: &str) -> laravel::Result<String> {
    two_factor::current_otp(secret)
}

/// `nextOtp()`: the one time password of the window after this one, which an authenticator shows
/// next.
fn next_otp(secret: &str) -> laravel::Result<String> {
    two_factor::oath_totp(secret, two_factor::timestamp() + 1)
}

/// `beforeEach`: `$this->admin = $this->loginAsAdmin(); Mail::fake();`.
async fn before_each() -> laravel::Result<(Admin, MailFake)> {
    let admin = login_as_admin().await?;

    Ok((admin, mail::fake()))
}

/// The session of the signed-in admin with these values on top, as `withSession` and
/// `session()->put()` / `session()->forget()` leave it.
fn admin_session_with(admin: &Admin, values: Value) -> Value {
    let mut session = admin_session(admin);

    if let (Value::Object(session), Value::Object(values)) = (&mut session, values) {
        session.extend(values);
    }

    session
}

async fn fresh(admin: &Admin) -> laravel::Result<Admin> {
    Admin::find_or_fail(admin.id).await
}

fn backup_codes_of(admin: &Admin) -> Vec<String> {
    admin
        .two_factor_backup_codes
        .as_ref()
        .and_then(Value::as_array)
        .map(|codes| {
            codes
                .iter()
                .filter_map(|code| code.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

// Setup

#[laravel::test]
async fn should_hand_an_authenticated_admin_the_2_fa_setup(app: Application) -> laravel::Result<()> {
    let (admin, _mail) = before_each().await?;

    app.get(route("admin.two_factor.setup"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_structure(json!(["qrCodeSvg", "qrCodeUrl"]));
    Ok(())
}

#[laravel::test]
async fn should_deny_a_guest_the_2_fa_setup(app: Application) -> laravel::Result<()> {
    let (_admin, _mail) = before_each().await?;

    // `auth('admin')->logout()`: the request carries no admin.
    app.get(route("admin.two_factor.setup"))
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_generate_a_secret_for_an_admin_setting_up_2_fa(app: Application) -> laravel::Result<()> {
    let (admin, _mail) = before_each().await?;

    assert_eq!(admin.two_factor_secret, None);

    app.get(route("admin.two_factor.setup"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await
        .assert_ok();

    assert!(fresh(&admin).await?.two_factor_secret.is_some());
    Ok(())
}

#[laravel::test]
async fn should_keep_the_secret_an_admin_already_has_on_setup(app: Application) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    let secret = two_factor_secret_for(&mut admin).await?;

    app.get(route("admin.two_factor.setup"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await
        .assert_ok();

    let stored = fresh(&admin).await?.two_factor_secret.unwrap_or_default();

    assert_eq!(crypt::decrypt::<String>(&stored)?, secret);
    Ok(())
}

#[laravel::test]
async fn should_not_expose_the_secret_to_a_session_that_has_not_passed_verification(
    app: Application,
) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    enable_two_factor(&mut admin).await?;

    app.get(route("admin.two_factor.setup"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    Ok(())
}

// Enable

#[laravel::test]
async fn should_enable_2_fa_with_a_valid_code_and_hand_back_the_backup_codes(app: Application) -> laravel::Result<()> {
    let (mut admin, mail) = before_each().await?;

    let secret = two_factor_secret_for(&mut admin).await?;

    let response = app
        .post(route("admin.two_factor.enable"))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({ "code": current_otp(&secret)? })))
        .await;

    response
        .assert_ok()
        .assert_json_path("message", trans("admin::app.account.messages.enabled-success", &[]))
        .assert_json_structure(json!(["message", "backup_codes"]));

    let admin = fresh(&admin).await?;

    assert!(admin.two_factor_enabled);
    assert!(admin.two_factor_verified_at.is_some());
    assert!(!backup_codes_of(&admin).is_empty());
    response.assert_session_has("two_factor_passed_for", admin.id);

    mail.assert_queued_where::<BackupCodesNotification>(|queued| queued.has_to(&admin.email));
    Ok(())
}

#[laravel::test]
async fn should_not_enable_2_fa_with_an_invalid_code(app: Application) -> laravel::Result<()> {
    let (mut admin, mail) = before_each().await?;

    two_factor_secret_for(&mut admin).await?;

    let response = app
        .post(route("admin.two_factor.enable"))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({ "code": "123456" })))
        .await;

    response.assert_unprocessable().assert_invalid(&["code"]);

    let admin = fresh(&admin).await?;

    assert!(!admin.two_factor_enabled);
    assert_eq!(admin.two_factor_verified_at, None);
    response.assert_session_missing("two_factor_passed_for");

    mail.assert_nothing_sent();
    Ok(())
}

/// `it('should require a six digit code to enable 2FA')`.
async fn require_a_six_digit_code_to_enable(app: &Application, payload: Value) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    two_factor_secret_for(&mut admin).await?;

    app.post(route("admin.two_factor.enable"))
        .with_session(admin_session(&admin))
        .form(form_fields(payload))
        .await
        .assert_invalid(&["code"]);

    assert!(!fresh(&admin).await?.two_factor_enabled);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_require_a_six_digit_code_to_enable_2_fa__dataset_too_short(app: Application) -> laravel::Result<()> {
    require_a_six_digit_code_to_enable(&app, json!({ "code": "123" })).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_require_a_six_digit_code_to_enable_2_fa__dataset_missing(app: Application) -> laravel::Result<()> {
    require_a_six_digit_code_to_enable(&app, json!({})).await
}

#[laravel::test(app = app_with_failing_mail_server)]
async fn should_still_enable_2_fa_when_the_backup_codes_email_cannot_be_delivered(
    app: Application,
) -> laravel::Result<()> {
    // `beforeEach` fakes the mailer, then `Mail::shouldReceive('to->send')` replaces the fake with
    // a mailer that throws: this application's mailer fails every send.
    let mut admin = login_as_admin().await?;

    let secret = two_factor_secret_for(&mut admin).await?;

    app.post(route("admin.two_factor.enable"))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({ "code": current_otp(&secret)? })))
        .await
        .assert_ok()
        .assert_json_structure(json!(["message", "backup_codes"]));

    assert!(fresh(&admin).await?.two_factor_enabled);
    Ok(())
}

// Disable

#[laravel::test]
async fn should_disable_2_fa_for_a_session_that_has_passed_verification(app: Application) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    enable_two_factor(&mut admin).await?;

    app.post(route("admin.two_factor.disable"))
        .with_session(admin_session_with(&admin, json!({ "two_factor_passed_for": admin.id })))
        .await
        .assert_ok()
        .assert_json_path("message", trans("admin::app.account.messages.disabled-success", &[]));

    let admin = fresh(&admin).await?;

    assert_eq!(admin.two_factor_secret, None);
    assert!(!admin.two_factor_enabled);
    assert_eq!(admin.two_factor_backup_codes, None);
    assert_eq!(admin.two_factor_verified_at, None);
    Ok(())
}

#[laravel::test]
async fn should_send_a_guest_to_the_login_page_rather_than_disable_2_fa(app: Application) -> laravel::Result<()> {
    let (_admin, _mail) = before_each().await?;

    app.post(route("admin.two_factor.disable"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

#[laravel::test]
async fn should_not_let_a_session_that_has_not_passed_verification_disable_2_fa(
    app: Application,
) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    enable_two_factor(&mut admin).await?;

    app.post(route("admin.two_factor.disable"))
        .with_session(admin_session(&admin))
        .await
        .assert_redirect_to(route("admin.two_factor.verify.form"));

    let admin = fresh(&admin).await?;

    assert!(admin.two_factor_enabled);
    assert!(admin.two_factor_secret.is_some());
    Ok(())
}

// Login Verification

#[laravel::test]
async fn should_verify_the_login_with_a_valid_totp_code(app: Application) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    let secret = enable_two_factor(&mut admin).await?;

    let response = app
        .post(route("admin.two_factor.verify.store"))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({ "code": current_otp(&secret)? })))
        .await;

    response
        .assert_redirect_to(route("admin.dashboard.index"))
        .assert_session_has("success", trans("admin::app.account.messages.verified-success", &[]));

    response.assert_session_has("two_factor_passed_for", admin.id);
    Ok(())
}

#[laravel::test]
async fn should_verify_the_login_with_a_backup_code_and_spend_it(app: Application) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    enable_two_factor(&mut admin).await?;

    let response = app
        .post(route("admin.two_factor.verify.store"))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({ "code": "670089" })))
        .await;

    response.assert_redirect_to(route("admin.dashboard.index"));

    response.assert_session_has("two_factor_passed_for", admin.id);

    let remaining = backup_codes_of(&fresh(&admin).await?);

    let mut spent_remains = false;
    let mut other_remains = false;
    for hash in &remaining {
        spent_remains |= hash::check("670089", hash).await;
        other_remains |= hash::check("569097", hash).await;
    }

    assert!(!spent_remains, "the spent backup code is still stored");
    assert!(other_remains, "the unspent backup code is gone");
    Ok(())
}

#[laravel::test]
async fn should_not_verify_the_login_with_an_invalid_code(app: Application) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    enable_two_factor(&mut admin).await?;

    let response = app
        .post(route("admin.two_factor.verify.store"))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({ "code": "999999" })))
        .await;

    response.assert_redirect().assert_invalid(&["code"]);

    response.assert_session_missing("two_factor_passed_for");
    Ok(())
}

/// `it('should require a six digit code to verify the login')`.
async fn require_a_six_digit_code_to_verify(app: &Application, payload: Value) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    enable_two_factor(&mut admin).await?;

    let response = app
        .post(route("admin.two_factor.verify.store"))
        .with_session(admin_session(&admin))
        .form(form_fields(payload))
        .await;

    response.assert_invalid(&["code"]);

    response.assert_session_missing("two_factor_passed_for");
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_require_a_six_digit_code_to_verify_the_login__dataset_too_short(
    app: Application,
) -> laravel::Result<()> {
    require_a_six_digit_code_to_verify(&app, json!({ "code": "123" })).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_require_a_six_digit_code_to_verify_the_login__dataset_missing(app: Application) -> laravel::Result<()> {
    require_a_six_digit_code_to_verify(&app, json!({})).await
}

#[laravel::test]
async fn should_accept_a_backup_code_only_once(app: Application) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    enable_two_factor(&mut admin).await?;

    let first = app
        .post(route("admin.two_factor.verify.store"))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({ "code": "670089" })))
        .await;

    first.assert_redirect_to(route("admin.dashboard.index"));

    // `session()->forget('two_factor_passed_for')`.
    app.post(route("admin.two_factor.verify.store"))
        .with_cookies_from(&first)
        .with_session(admin_session_with(&admin, json!({ "two_factor_passed_for": null })))
        .form(form_fields(json!({ "code": "670089" })))
        .await
        .assert_redirect()
        .assert_invalid(&["code"]);
    Ok(())
}

// End To End

#[laravel::test]
async fn should_walk_an_admin_through_setup_enabling_verification_and_disabling(
    app: Application,
) -> laravel::Result<()> {
    let (admin, _mail) = before_each().await?;

    let setup = app
        .get(route("admin.two_factor.setup"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await;

    setup
        .assert_ok()
        .assert_json_structure(json!(["qrCodeSvg", "qrCodeUrl"]));

    let stored = fresh(&admin).await?.two_factor_secret.unwrap_or_default();
    let secret: String = crypt::decrypt(&stored)?;

    let enable = app
        .post(route("admin.two_factor.enable"))
        .with_cookies_from(&setup)
        .with_session(admin_session(&admin))
        .form(form_fields(json!({ "code": current_otp(&secret)? })))
        .await;

    enable
        .assert_ok()
        .assert_json_structure(json!(["message", "backup_codes"]));

    assert!(fresh(&admin).await?.two_factor_enabled);

    // Enabling spent the code of the current window, so the login is verified with the next one.
    let verify = app
        .post(route("admin.two_factor.verify.store"))
        .with_cookies_from(&enable)
        .with_session(admin_session(&admin))
        .form(form_fields(json!({ "code": next_otp(&secret)? })))
        .await;

    verify.assert_redirect_to(route("admin.dashboard.index"));

    verify.assert_session_has("two_factor_passed_for", admin.id);

    app.post(route("admin.two_factor.disable"))
        .with_cookies_from(&verify)
        .with_session(admin_session(&admin))
        .await
        .assert_ok();

    assert!(!fresh(&admin).await?.two_factor_enabled);
    Ok(())
}

#[laravel::test]
async fn should_not_accept_a_verification_another_admin_passed_in_the_same_session(
    app: Application,
) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    enable_two_factor(&mut admin).await?;

    let other_admin = Admin::factory().create().await?;

    app.post(route("admin.two_factor.disable"))
        .with_session(admin_session_with(
            &admin,
            json!({ "two_factor_passed_for": other_admin.id }),
        ))
        .await
        .assert_redirect_to(route("admin.two_factor.verify.form"));

    assert!(fresh(&admin).await?.two_factor_enabled);
    Ok(())
}

#[laravel::test]
async fn should_drop_a_passed_verification_when_someone_logs_in_again(app: Application) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    enable_two_factor(&mut admin).await?;

    let password = "admin123";

    let victim = create!(Admin::factory() {
        password: Some(hash::make(password).await?),
        status: true,
    })
    .await?;

    let response = app
        .post(route("admin.session.store"))
        .with_session(admin_session_with(&admin, json!({ "two_factor_passed_for": admin.id })))
        .form(form_fields(json!({ "email": victim.email, "password": password })))
        .await;

    response.assert_session_missing("two_factor_passed_for");
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_code_that_has_already_been_used(app: Application) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    let secret = enable_two_factor(&mut admin).await?;

    let code = current_otp(&secret)?;

    let first = app
        .post(route("admin.two_factor.verify.store"))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({ "code": code })))
        .await;

    first.assert_redirect_to(route("admin.dashboard.index"));

    // `session()->forget('two_factor_passed_for')`.
    let second = app
        .post(route("admin.two_factor.verify.store"))
        .with_cookies_from(&first)
        .with_session(admin_session_with(&admin, json!({ "two_factor_passed_for": null })))
        .form(form_fields(json!({ "code": code })))
        .await;

    second.assert_invalid(&["code"]);

    second.assert_session_missing("two_factor_passed_for");
    Ok(())
}

// Reaching The Verification Screen

#[laravel::test]
async fn should_show_the_verification_screen_to_an_admin_who_still_has_to_verify(
    app: Application,
) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    enable_two_factor(&mut admin).await?;

    app.get(route("admin.two_factor.verify.form"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_send_a_guest_away_from_the_verification_screen(app: Application) -> laravel::Result<()> {
    let (_admin, _mail) = before_each().await?;

    app.get(route("admin.two_factor.verify.form"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

#[laravel::test]
async fn should_send_a_guest_away_rather_than_fail_on_a_posted_code(app: Application) -> laravel::Result<()> {
    let (_admin, _mail) = before_each().await?;

    app.post(route("admin.two_factor.verify.store"))
        .form(form_fields(json!({ "code": "123456" })))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

#[laravel::test]
async fn should_send_an_admin_with_two_factor_authentication_off_away_from_the_verification_screen(
    app: Application,
) -> laravel::Result<()> {
    let (admin, _mail) = before_each().await?;

    app.get(route("admin.two_factor.verify.form"))
        .with_session(admin_session(&admin))
        .await
        .assert_redirect_to(route("admin.dashboard.index"));
    Ok(())
}

#[laravel::test]
async fn should_send_an_admin_with_two_factor_authentication_off_away_from_a_posted_code(
    app: Application,
) -> laravel::Result<()> {
    let (admin, _mail) = before_each().await?;

    app.post(route("admin.two_factor.verify.store"))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({ "code": "123456" })))
        .await
        .assert_redirect_to(route("admin.dashboard.index"));
    Ok(())
}

#[laravel::test]
async fn should_send_an_admin_who_has_already_verified_away_from_the_verification_screen(
    app: Application,
) -> laravel::Result<()> {
    let (mut admin, _mail) = before_each().await?;

    enable_two_factor(&mut admin).await?;

    // `session()->put('two_factor_passed_for', $this->admin->id)`.
    app.get(route("admin.two_factor.verify.form"))
        .with_session(admin_session_with(&admin, json!({ "two_factor_passed_for": admin.id })))
        .await
        .assert_redirect_to(route("admin.dashboard.index"));
    Ok(())
}
