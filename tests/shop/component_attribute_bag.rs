//! Not a port: `<x-shop::flat-picker.date {{ $attributes }}>`, where a component hands its own
//! attribute bag on to the component it renders.

use app::support::views::render_component;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn should_hand_a_date_control_bound_limits_on_to_its_date_picker(_app: Application) -> laravel::Result<()> {
    let html = render_component(
        "shop::form.control-group.control",
        json!({ "type": "date", "name": "booking[date]", ":min-date": "minDate", ":disable": "disabledDates" }),
    )?;

    let picker = html.split("<v-date-picker").nth(1).expect("a date picker");
    let picker = &picker[..picker.find('>').unwrap()];
    assert!(picker.contains(r#":min-date="minDate""#), "{html}");
    assert!(picker.contains(r#":disable="disabledDates""#), "{html}");
    Ok(())
}
