//! Not a port: the panel's screens that no other test opens.

use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::{
    ScreenAssertions, admin_session, assert_inertia_component, login_as_admin, page_props, route, route_with,
};

#[laravel::test]
async fn should_show_the_help_and_resources_page_to_a_signed_in_admin(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.help.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_inertia_component(&response, "Admin/Help/Index");
    response.assert_screen_shows(&trans("admin::app.help.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_show_the_reset_password_form_for_the_token_the_link_carries(app: Application) -> laravel::Result<()> {
    let response = app
        .get(format!(
            "{}?email=admin%40example.com",
            route_with("admin.reset_password.create", vec!["a-token".into()])
        ))
        .await;

    response.assert_ok();
    assert_inertia_component(&response, "Admin/Users/ResetPassword/Create");
    let props = page_props(&response);
    assert_eq!(props["token"], json!("a-token"));
    assert_eq!(props["email"], json!("admin@example.com"));
    Ok(())
}

/// The test application with `config(['app.debug' => false])`, which renders error pages.
fn app_without_debug() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

#[laravel::test(app = app_without_debug)]
async fn should_answer_an_unknown_panel_url_with_the_panels_error_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(format!(
            "{}/no-such-screen",
            route("admin.dashboard.index").trim_end_matches("/dashboard")
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_status(404);
    assert_inertia_component(&response, "Admin/Errors/Index");
    assert_eq!(page_props(&response)["errorCode"], json!(404));
    Ok(())
}

#[laravel::test]
async fn should_send_a_guest_only_what_the_sign_in_screen_draws(app: Application) -> laravel::Result<()> {
    let response = app.get(route("admin.session.create")).await;

    response.assert_ok();
    assert_inertia_component(&response, "Admin/Users/Sessions/Create");
    let panel = page_props(&response)["panel"].clone();
    assert_eq!(panel["admin"], json!(null));
    assert_eq!(panel["menu"], json!([]));
    assert_eq!(panel["permissions"], json!([]));
    assert_eq!(panel["core"]["channels"], json!([]));
    assert_eq!(panel["core"]["currencies"], json!([]));
    assert_eq!(panel["core"]["view_data"], json!({}));
    assert_eq!(panel["app"]["config"], json!({}));
    let mut configs = panel["core"]["configs"]
        .as_object()
        .expect("configs")
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    configs.sort();
    assert_eq!(
        configs,
        [
            "general.design.admin_logo.favicon",
            "general.design.admin_logo.logo_image"
        ]
    );
    assert!(panel["csrf_token"].as_str().is_some_and(|token| !token.is_empty()));

    let admin = login_as_admin().await?;
    let signed_in = app
        .get(route("admin.dashboard.index"))
        .with_session(admin_session(&admin))
        .await;
    let panel = page_props(&signed_in)["panel"].clone();
    assert!(
        panel["core"]["channels"]
            .as_array()
            .is_some_and(|channels| !channels.is_empty())
    );
    assert!(panel["menu"].as_array().is_some_and(|menu| !menu.is_empty()));
    Ok(())
}
