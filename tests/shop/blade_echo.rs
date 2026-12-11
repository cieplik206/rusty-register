//! Not a port: Blade's `{{ }}` echo of booleans, which MiniJinja prints as `true` and `false`.

use app::support::views::render_component;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn should_echo_a_false_prop_as_nothing_so_a_modal_starts_closed(_app: Application) -> laravel::Result<()> {
    let html = render_component("shop::modal", json!({}))?;

    assert!(html.contains(r#"is-active="""#), "{html}");
    Ok(())
}

#[laravel::test]
async fn should_echo_a_true_prop_as_one(_app: Application) -> laravel::Result<()> {
    let html = render_component("shop::modal", json!({ "is-active": true }))?;

    assert!(html.contains(r#"is-active="1""#), "{html}");
    Ok(())
}
