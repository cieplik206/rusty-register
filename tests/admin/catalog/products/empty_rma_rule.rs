//! Not a port: the edit form posts an empty `rma_rule_id` when no RMA rule is chosen, which
//! Laravel's `ConvertEmptyStringsToNull` makes null for the `nullable` rule.

use app::support::translator;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::{create_simple_product, default_channel_code};
use crate::support::{admin_session, login_as_admin, route_with};

#[laravel::test]
async fn should_accept_an_empty_rma_rule_as_no_rule(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "sku": product.sku,
            "url_key": product.attribute_value("url_key").await?,
            "name": "a".repeat(256),
            "rma_rule_id": "",
            "channel": default_channel_code().await?,
            "locale": translator::locale(),
        }))
        .await
        .assert_invalid(&["name"])
        .assert_valid(&["rma_rule_id"]);
    Ok(())
}
