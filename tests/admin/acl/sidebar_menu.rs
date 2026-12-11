//! The sidebar of an admin whose role reaches one nested page: like Bagisto, whose menu points a
//! parent at its first child on its own item objects each time the layout reads it, the top-level
//! link leads to that page.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, page_props, route};

#[laravel::test]
async fn should_link_the_top_level_sales_item_to_the_only_rma_page_the_role_reaches(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["sales", "sales.rma", "sales.rma.reasons"]).await?;

    let reasons = route("admin.sales.rma.reasons.index");

    let response = app.get(&reasons).with_session(admin_session(&admin)).await;
    response.assert_ok();

    // The panel builds its sidebar from the menu the server shares (`panel.menu`).
    let menu = page_props(&response)["panel"]["menu"].clone();
    let sales = menu
        .as_array()
        .and_then(|items| items.iter().find(|item| item["key"] == "sales"))
        .unwrap_or_else(|| panic!("the menu has a Sales item: {menu}"));

    assert_eq!(
        sales["url"].as_str(),
        Some(reasons.as_str()),
        "the top-level Sales link leads to {reasons}"
    );
    Ok(())
}
