//! Port of `Core/tests/Unit/MenuTest.php`.
//!
//! `processSubMenuItems` is protected in PHP and invoked through reflection; the Rust port calls
//! it directly.

use app::support::core::config;
use app::support::menu::{Menu, MenuItem};
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// `beforeEach`: the admin menu configuration the tests build menus from.
fn set_admin_menu_config() {
    config::set(
        "menu.admin",
        json!([
            {
                "key": "dashboard",
                "name": "admin::app.components.layouts.sidebar.dashboard",
                "route": "admin.dashboard.index",
                "sort": 1,
                "icon": "icon-dashboard",
            }, {
                "key": "sales",
                "name": "admin::app.components.layouts.sidebar.sales",
                "route": "admin.sales.orders.index",
                "sort": 2,
                "icon": "icon-sales",
            }, {
                "key": "sales.orders",
                "name": "admin::app.components.layouts.sidebar.orders",
                "route": "admin.sales.orders.index",
                "sort": 1,
                "icon": "",
            },
        ]),
    );
}

fn admin_menu_config() -> Vec<Value> {
    config::get("menu.admin")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

#[laravel::test]
async fn should_add_and_get_menu_items(_app: Application) -> laravel::Result<()> {
    set_admin_menu_config();

    let mut menu = Menu::new();

    for menu_item in admin_menu_config() {
        menu.add_item(MenuItem {
            key: menu_item["key"].as_str().unwrap_or_default().to_owned(),
            name: trans(menu_item["name"].as_str().unwrap_or_default(), &[]),
            route: menu_item["route"].as_str().unwrap_or_default().to_owned(),
            sort: menu_item["sort"].as_i64().unwrap_or_default(),
            icon: menu_item["icon"].as_str().unwrap_or_default().to_owned(),
            children: Vec::new(),
        });
    }

    let menu_items = menu.items("admin")?;

    let first = menu_items.first().expect("the menu has items");

    assert_eq!(first.key, "dashboard");

    assert_eq!(
        first.name,
        trans("admin::app.components.layouts.sidebar.dashboard", &[])
    );

    assert_eq!(first.route, "admin.dashboard.index");

    assert_eq!(first.sort, 1);

    assert_eq!(first.icon, "icon-dashboard");

    assert_eq!(menu_items.last().expect("the menu has items").key, "sales");
    Ok(())
}

#[laravel::test]
async fn should_process_sub_menu_items(_app: Application) {
    set_admin_menu_config();

    let menu = Menu::new();

    let sub_menu_items = menu.process_sub_menu_items(&Value::Array(admin_menu_config()));

    assert_eq!(sub_menu_items.len(), 3);

    let first = sub_menu_items.first().expect("there are sub menu items");

    assert_eq!(first.key, "dashboard");

    assert_eq!(
        first.name,
        trans("admin::app.components.layouts.sidebar.dashboard", &[])
    );

    assert_eq!(first.route, "admin.dashboard.index");

    assert_eq!(first.sort, 1);

    assert_eq!(first.icon, "icon-dashboard");

    let last = sub_menu_items.last().expect("there are sub menu items");

    assert_eq!(last.key, "sales");

    assert_eq!(last.name, trans("admin::app.components.layouts.sidebar.sales", &[]));
}
