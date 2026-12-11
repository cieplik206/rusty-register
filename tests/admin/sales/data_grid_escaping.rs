//! Port of `packages/Webkul/Admin/tests/Feature/Sales/DataGridEscapingTest.php`.

use app::models::rma::RMAStatus;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::{datagrid, params};
use crate::support::{admin_session, login_as_admin, route_with};

// Attribute Escaping

#[laravel::test]
async fn should_escape_a_quote_in_a_grid_value_that_a_closure_puts_inside_an_html_attribute(
    app: Application,
) -> laravel::Result<()> {
    let status = create!(RMAStatus {
        title: "Breakout",
        status: true,
        color: "red\" onmouseover=\"alert(1)",
    })
    .await?;

    let admin = login_as_admin().await?;

    let response = datagrid(app.get(route_with(
        "admin.sales.rma.statuses.index",
        params(json!({ "filters": { "id": [status.id] } })),
    )))
    .with_session(admin_session(&admin))
    .await;

    response.assert_ok();

    let records = response.json()["records"].clone();
    let record = records
        .as_array()
        .and_then(|records| records.iter().find(|record| record["id"] == json!(status.id)))
        .cloned()
        .unwrap_or(Value::Null);

    let cell = record["color"].as_str().unwrap_or_default().to_owned();

    assert!(
        cell.contains("style=\"background: red&quot; onmouseover=&quot;alert(1);\""),
        "expected the quote to be escaped, got {cell:?}"
    );
    assert!(
        !cell.contains("style=\"background: red\" onmouseover=\"alert(1);\""),
        "expected the quote not to break out of the attribute, got {cell:?}"
    );
    Ok(())
}
