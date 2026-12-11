//! Port of `DataGrid/tests/Unit/ActionTest.php`.
//!
//! An action's `url` and `title` are values or closures (`Computed`); `toBe` on a closure is its
//! identity, so the array form's `url` is checked to be the very closure the action was given.

use app::data_grid::{Action, Computed, MassAction, Row};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// `(object) $attributes`.
fn row(attributes: Value) -> Row {
    match attributes {
        Value::Object(map) => map,
        _ => Row::new(),
    }
}

// ============================================================================
// Action
// ============================================================================

#[laravel::test]
async fn should_show_an_action_that_has_no_condition(_app: Application) {
    let action = Action {
        index: "edit".to_owned(),
        icon: json!("icon-edit"),
        title: Computed::Value(json!("Edit")),
        method: "GET".to_owned(),
        url: Computed::closure(|_| json!("/edit")),
        condition: None,
    };

    assert!(action.is_visible(&row(json!({}))));
}

fn decides_visibility_from_the_condition(status: Value, visible: bool) {
    let action = Action {
        index: String::new(),
        icon: json!(""),
        title: Computed::Value(json!("Delete")),
        method: "DELETE".to_owned(),
        url: Computed::closure(|_| json!("/delete")),
        condition: Some(Computed::closure(|row| row["status"].clone())),
    };

    assert_eq!(action.is_visible(&row(json!({ "status": status }))), visible);
}

#[laravel::test]
async fn should_decide_visibility_from_the_condition_closure_cast_to_a_boolean__dataset_truthy(_app: Application) {
    decides_visibility_from_the_condition(json!(1), true);
}

#[laravel::test]
async fn should_decide_visibility_from_the_condition_closure_cast_to_a_boolean__dataset_falsy(_app: Application) {
    decides_visibility_from_the_condition(json!(0), false);
}

#[laravel::test]
async fn should_decide_visibility_from_the_condition_closure_cast_to_a_boolean__dataset_empty_string(
    _app: Application,
) {
    decides_visibility_from_the_condition(json!(""), false);
}

#[laravel::test]
async fn should_decide_visibility_from_the_condition_closure_cast_to_a_boolean__dataset_string(_app: Application) {
    decides_visibility_from_the_condition(json!("active"), true);
}

#[laravel::test]
async fn should_only_evaluate_a_condition_that_is_a_closure(_app: Application) {
    let action = Action {
        index: String::new(),
        icon: json!(""),
        title: Computed::Value(json!("Delete")),
        method: "DELETE".to_owned(),
        url: Computed::closure(|_| json!("/delete")),
        condition: Some(Computed::Value(json!(false))),
    };

    assert!(action.is_visible(&row(json!({}))));
}

#[laravel::test]
async fn should_convert_an_action_to_its_array_form_without_the_condition(_app: Application) {
    let url = Computed::closure(|_| json!("/edit"));

    let action = Action {
        index: "edit".to_owned(),
        icon: json!("icon-edit"),
        title: Computed::Value(json!("Edit")),
        method: "GET".to_owned(),
        url: url.clone(),
        condition: Some(Computed::closure(|_| json!(true))),
    };

    let array = action.to_array();

    assert_eq!(array.index, "edit");
    assert_eq!(array.icon, json!("icon-edit"));
    assert!(array.title.same_as(&Computed::Value(json!("Edit"))));
    assert_eq!(array.method, "GET");
    assert!(array.url.same_as(&url));
}

// ============================================================================
// Mass Action
// ============================================================================

#[laravel::test]
async fn should_convert_a_mass_action_to_its_array_form_with_empty_options_by_default(_app: Application) {
    let mass_action = MassAction::new("icon-delete", "Delete", "POST", "/mass-delete");

    assert_eq!(
        mass_action.to_array(),
        json!({
            "icon": "icon-delete",
            "title": "Delete",
            "method": "POST",
            "url": "/mass-delete",
            "options": [],
        })
    );
}
