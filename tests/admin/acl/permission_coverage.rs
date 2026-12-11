//! Port of `packages/Webkul/Admin/tests/Feature/Acl/PermissionCoverageTest.php`.

// The dataset rows keep the names the porting tool gives them, `__dataset_` included.
#![allow(non_snake_case)]

use app::models::user::Admin;
use app::support::{acl, routes};
use laravel::http::{Method, client};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route_with};

/// `permissionWithAncestors()`: the permission together with every ancestor key, the way the roles
/// form grants a leaf.
fn permission_with_ancestors(permission: &str) -> Vec<String> {
    let segments: Vec<&str> = permission.split('.').collect();

    (1..=segments.len()).map(|depth| segments[..depth].join(".")).collect()
}

/// `requestAclRoute()`: call the named route with its own verb, every parameter set to an id no
/// row can have.
async fn request_acl_route(app: &Application, admin: &Admin, route_name: &str) -> TestResponse {
    let (methods, uri) = routes::methods_and_uri(route_name).expect("the route is named");
    let method = methods.split('|').next().expect("the route has a method");

    let parameters = uri
        .split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}'))
        .map(|(name, _)| routes::Param::Named(name.trim_end_matches('?').to_owned(), i64::MAX.to_string()))
        .collect();

    app.request(
        Method::from_bytes(method.as_bytes()).expect("a valid method"),
        route_with(route_name, parameters),
    )
    .with_session(admin_session(admin))
    .json(json!({}))
    .await
}

/// `assertNotDeniedByAcl()`: the bouncer let the request through, whatever the controller then
/// decided.
fn assert_not_denied_by_acl(response: &TestResponse) {
    assert!(
        ![401, 403].contains(&response.status().as_u16()),
        "expected the ACL to let the request through, got status {}",
        response.status()
    );

    assert!(
        !response.text().contains("This action is unauthorized"),
        "expected the ACL to let the request through, got:\n{}",
        response.text()
    );
}

/// `it('should deny an admin holding every permission except the one governing the route')`.
async fn deny_every_permission_but_the_governing_one(
    app: &Application,
    route_name: &str,
    permission: &str,
) -> laravel::Result<()> {
    let permissions: Vec<&str> = acl::items()
        .iter()
        .map(|item| item.key.as_str())
        .filter(|key| *key != permission)
        .collect();

    let admin = login_as_admin_with_permissions(&permissions).await?;

    request_acl_route(app, &admin, route_name).await.assert_unauthorized();
    Ok(())
}

/// `it('should not deny an admin holding the permission governing the route and its ancestors')`.
async fn allow_the_governing_permission_and_its_ancestors(
    app: &Application,
    route_name: &str,
    permission: &str,
) -> laravel::Result<()> {
    let _http = client::fake();

    let permissions = permission_with_ancestors(permission);
    let permissions: Vec<&str> = permissions.iter().map(String::as_str).collect();

    let admin = login_as_admin_with_permissions(&permissions).await?;

    assert_not_denied_by_acl(&request_acl_route(app, &admin, route_name).await);
    Ok(())
}

/// The `acl governed routes` dataset: every route named in `acl.php` with the key that governs it,
/// the last entry naming a route winning as the bouncer resolves it. Each row is one denied and one
/// granted test, in the PHP order: every denied row first, then every granted row.
macro_rules! acl_governed_routes {
    ($($deny:ident, $allow:ident => $route:literal, $permission:literal;)*) => {
        // Access Denied

        $(
            #[laravel::test]
            async fn $deny(app: Application) -> laravel::Result<()> {
                deny_every_permission_but_the_governing_one(&app, $route, $permission).await
            }
        )*

        // Access Granted

        $(
            #[laravel::test]
            async fn $allow(app: Application) -> laravel::Result<()> {
                allow_the_governing_permission_and_its_ancestors(&app, $route, $permission).await
            }
        )*
    };
}

acl_governed_routes! {
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_dashboard_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_dashboard_index
        => "admin.dashboard.index", "dashboard";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_dashboard_stats,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_dashboard_stats
        => "admin.dashboard.stats", "dashboard";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_orders_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_orders_index
        => "admin.sales.orders.index", "sales.orders";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_orders_search,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_orders_search
        => "admin.sales.orders.search", "sales.orders";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_orders_create,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_orders_create
        => "admin.sales.orders.create", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_orders_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_orders_store
        => "admin.sales.orders.store", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_orders_reorder,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_ord_72015aa9
        => "admin.sales.orders.reorder", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_cart_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_cart_index
        => "admin.sales.cart.index", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_cart_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_cart_store
        => "admin.sales.cart.store", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_cart_store_coupon,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_car_0e83b18b
        => "admin.sales.cart.store_coupon", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_cart_items_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_car_38036445
        => "admin.sales.cart.items.store", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_cart_items_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_car_383519a9
        => "admin.sales.cart.items.update", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_cart_items_destroy,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_car_9e531a09
        => "admin.sales.cart.items.destroy", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_cart_remove_coupon,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_car_c560239a
        => "admin.sales.cart.remove_coupon", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_cart_add_f73a2bad,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_car_dbbc60f3
        => "admin.sales.cart.addresses.store", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_cart_shi_0c71dd8e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_car_833cc105
        => "admin.sales.cart.shipping_methods.store", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_cart_pay_eba360cd,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_car_129c8a86
        => "admin.sales.cart.payment_methods.store", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_34936019,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_ef5a5c9c
        => "admin.customers.customers.cart.store", "sales.orders.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_orders_view,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_orders_view
        => "admin.sales.orders.view", "sales.orders.view";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_orders_comment,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_ord_f79cd5bf
        => "admin.sales.orders.comment", "sales.orders.view";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_orders_cancel,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_orders_cancel
        => "admin.sales.orders.cancel", "sales.orders.cancel";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_invoices_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_inv_1bcde96c
        => "admin.sales.invoices.index", "sales.invoices";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_invoices_view,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_invoices_view
        => "admin.sales.invoices.view", "sales.invoices.view";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_invoices_print,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_inv_7dd719e1
        => "admin.sales.invoices.print", "sales.invoices.view";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_invoices_5924b0c3,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_inv_4f26052f
        => "admin.sales.invoices.send_duplicate_email", "sales.invoices.view";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_invoices_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_inv_c2bb7c9c
        => "admin.sales.invoices.store", "sales.invoices.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_invoices_81ce7759,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_inv_104e49fb
        => "admin.sales.invoices.mass_update.state", "sales.invoices.update";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_shipments_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_shi_41d8b9e6
        => "admin.sales.shipments.index", "sales.shipments";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_shipments_view,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_shi_c2e7c55b
        => "admin.sales.shipments.view", "sales.shipments.view";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_shipments_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_shi_5f94eacf
        => "admin.sales.shipments.store", "sales.shipments.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_refunds_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_refunds_index
        => "admin.sales.refunds.index", "sales.refunds";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_refunds_view,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_refunds_view
        => "admin.sales.refunds.view", "sales.refunds.view";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_refunds_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_refunds_store
        => "admin.sales.refunds.store", "sales.refunds.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_refunds_361cef25,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_ref_f84c3779
        => "admin.sales.refunds.update_totals", "sales.refunds.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_transactions_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_tra_6f882949
        => "admin.sales.transactions.index", "sales.transactions";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_transactions_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_tra_16764f2b
        => "admin.sales.transactions.store", "sales.transactions";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_transactions_view,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_tra_16af99ea
        => "admin.sales.transactions.view", "sales.transactions.view";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requests_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_129aa18e
        => "admin.sales.rma.requests.index", "sales.rma.requests";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requests_view,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_1ceada38
        => "admin.sales.rma.requests.view", "sales.rma.requests";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requ_6d058956,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_e28f306e
        => "admin.sales.rma.requests.get_messages", "sales.rma.requests";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requ_175904a0,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_988eb0f7
        => "admin.sales.rma.requests.attachment", "sales.rma.requests";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requests_image,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_92a8ca4e
        => "admin.sales.rma.requests.image", "sales.rma.requests";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requ_ff3d2880,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_1aa09fc9
        => "admin.sales.rma.requests.get_order_items", "sales.rma.requests";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requ_8f4ab62c,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_2d824ea8
        => "admin.sales.rma.requests.get_resolution_reasons", "sales.rma.requests";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requ_ded8bf37,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_a721fc6b
        => "admin.sales.rma.requests.send_message", "sales.rma.requests";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requ_53bdb9d5,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_311ae461
        => "admin.sales.rma.requests.update_status", "sales.rma.requests";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requ_72338de2,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_f2c67108
        => "admin.sales.rma.requests.re_open", "sales.rma.requests";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requ_793403ea,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_27e58c41
        => "admin.sales.rma.requests.create", "sales.rma.requests.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_requests_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_3b85ae78
        => "admin.sales.rma.requests.store", "sales.rma.requests.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_reasons_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_aee394a5
        => "admin.sales.rma.reasons.index", "sales.rma.reasons";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_reasons_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_4b16380a
        => "admin.sales.rma.reasons.store", "sales.rma.reasons.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_reasons_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_9df7c1c2
        => "admin.sales.rma.reasons.edit", "sales.rma.reasons.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_reasons_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_c6bd16fe
        => "admin.sales.rma.reasons.update", "sales.rma.reasons.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_reas_01f61b22,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_ad93b9aa
        => "admin.sales.rma.reasons.mass_update", "sales.rma.reasons.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_reasons_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_3e81f6a3
        => "admin.sales.rma.reasons.delete", "sales.rma.reasons.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_reas_2c07c0db,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_0d4cbf88
        => "admin.sales.rma.reasons.mass_delete", "sales.rma.reasons.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_rules_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_28216fa6
        => "admin.sales.rma.rules.index", "sales.rma.rules";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_rules_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_c2395c9c
        => "admin.sales.rma.rules.store", "sales.rma.rules.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_rules_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_8effa617
        => "admin.sales.rma.rules.edit", "sales.rma.rules.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_rules_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_b3548a4c
        => "admin.sales.rma.rules.update", "sales.rma.rules.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_rule_62bcc2eb,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_a535d5ca
        => "admin.sales.rma.rules.mass_update", "sales.rma.rules.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_rules_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_81eef25c
        => "admin.sales.rma.rules.delete", "sales.rma.rules.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_rule_956be95f,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_0e20b6c7
        => "admin.sales.rma.rules.mass_delete", "sales.rma.rules.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_statuses_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_1be77e7e
        => "admin.sales.rma.statuses.index", "sales.rma.statuses";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_statuses_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_de7f568e
        => "admin.sales.rma.statuses.store", "sales.rma.statuses.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_statuses_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_759ef4fc
        => "admin.sales.rma.statuses.edit", "sales.rma.statuses.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_stat_860b2f36,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_d1c279ed
        => "admin.sales.rma.statuses.update", "sales.rma.statuses.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_stat_f211324d,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_ac61d1c8
        => "admin.sales.rma.statuses.mass_update", "sales.rma.statuses.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_stat_4fc6b0bf,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_6128db22
        => "admin.sales.rma.statuses.delete", "sales.rma.statuses.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_stat_114fddae,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_677a8e69
        => "admin.sales.rma.statuses.mass_delete", "sales.rma.statuses.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_cust_4452a0ab,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_f80f918e
        => "admin.sales.rma.custom_fields.index", "sales.rma.custom-fields";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_cust_00036b8b,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_b1487328
        => "admin.sales.rma.custom_fields.create", "sales.rma.custom-fields.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_cust_dbf3a298,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_28572f1e
        => "admin.sales.rma.custom_fields.store", "sales.rma.custom-fields.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_cust_99c99a4e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_3f53fa07
        => "admin.sales.rma.custom_fields.edit", "sales.rma.custom-fields.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_cust_cc2913bc,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_42d0066e
        => "admin.sales.rma.custom_fields.update", "sales.rma.custom-fields.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_cust_9a7f3408,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_336a54f2
        => "admin.sales.rma.custom_fields.mass_update", "sales.rma.custom-fields.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_cust_6552ed7d,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_a422b6aa
        => "admin.sales.rma.custom_fields.delete", "sales.rma.custom-fields.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_rma_cust_f03f8689,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_rma_c978b72e
        => "admin.sales.rma.custom_fields.mass_delete", "sales.rma.custom-fields.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_eu_withd_65ae7b98,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_eu_f55491db
        => "admin.sales.eu_withdrawals.index", "sales.eu_withdrawals";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_eu_withd_eafc52ff,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_eu_c0cf800b
        => "admin.sales.eu_withdrawals.view", "sales.eu_withdrawals.view";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_eu_withd_56e64f03,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_eu_902f8c00
        => "admin.sales.eu_withdrawals.decline", "sales.eu_withdrawals.decline";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_eu_withd_78082c56,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_eu_b82327a9
        => "admin.sales.eu_withdrawals.mark_refunded", "sales.eu_withdrawals.mark_refunded";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_eu_withd_09ca2e5e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_eu_6477228f
        => "admin.sales.eu_withdrawals.resend_confirmation", "sales.eu_withdrawals.resend_confirmation";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_bookings_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_boo_badd88a5
        => "admin.sales.bookings.index", "sales.bookings";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_bookings_get,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_bookings_get
        => "admin.sales.bookings.get", "sales.bookings";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_products_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_90b52a0a
        => "admin.catalog.products.index", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_products_search,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_6d2edb35
        => "admin.catalog.products.search", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_d9aa16d2,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_b4ce703a
        => "admin.catalog.products.file.download", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_918285a8,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_6852a226
        => "admin.catalog.products.bundle.options", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_c1c5ffa1,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_2efc3b5b
        => "admin.catalog.products.configurable.options", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_1141802e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_23c5caca
        => "admin.catalog.products.downloadable.options", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_681180cd,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_682deb40
        => "admin.catalog.products.downloadable.link_file", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_469e35ec,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_48aab458
        => "admin.catalog.products.downloadable.sample_file", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_80d6db57,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_2317f3f8
        => "admin.catalog.products.grouped.options", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_92dfa724,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_4a1e237e
        => "admin.catalog.products.simple.customizable_options", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_9c1c48e7,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_6786f9e0
        => "admin.catalog.products.virtual.customizable_options", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_booking_698ac37d,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_boo_249231c3
        => "admin.sales.booking_product.config", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_sales_booking_ba2c89a0,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_sales_boo_b056197d
        => "admin.sales.booking_product.slots", "catalog.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_products_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_fd4d71c2
        => "admin.catalog.products.store", "catalog.products.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_products_copy,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_52c43af6
        => "admin.catalog.products.copy", "catalog.products.copy";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_products_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_1be13bb6
        => "admin.catalog.products.edit", "catalog.products.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_products_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_5100dc4b
        => "admin.catalog.products.update", "catalog.products.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_ceeb836f,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_3261c57b
        => "admin.catalog.products.update_inventories", "catalog.products.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_ccb00b2d,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_4d6d5274
        => "admin.catalog.products.mass_update", "catalog.products.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_ecff736b,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_6d172c3d
        => "admin.catalog.products.upload_link", "catalog.products.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_a7c89e9e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_40e8990a
        => "admin.catalog.products.upload_sample", "catalog.products.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_products_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_fc0bd65e
        => "admin.catalog.products.delete", "catalog.products.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_produc_aa700173,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_p_2f9257be
        => "admin.catalog.products.mass_delete", "catalog.products.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_categories_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_c_87f9548e
        => "admin.catalog.categories.index", "catalog.categories";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_catego_50e720ea,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_c_29cf6744
        => "admin.catalog.categories.search", "catalog.categories";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_categories_tree,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_c_8d8b430f
        => "admin.catalog.categories.tree", "catalog.categories";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_catego_7910d971,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_c_11372161
        => "admin.catalog.categories.create", "catalog.categories.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_categories_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_c_ab22c447
        => "admin.catalog.categories.store", "catalog.categories.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_categories_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_c_5937f939
        => "admin.catalog.categories.edit", "catalog.categories.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_catego_ff8b4c7e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_c_5df6f199
        => "admin.catalog.categories.update", "catalog.categories.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_catego_23a261f2,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_c_b1041750
        => "admin.catalog.categories.mass_update", "catalog.categories.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_catego_c3e52f6a,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_c_77114ee7
        => "admin.catalog.categories.delete", "catalog.categories.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_catego_7abe2675,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_c_20d28def
        => "admin.catalog.categories.mass_delete", "catalog.categories.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_attributes_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_a_2607fb8e
        => "admin.catalog.attributes.index", "catalog.attributes";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_attrib_d46355f1,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_a_30d3fa45
        => "admin.catalog.attributes.options", "catalog.attributes";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_attrib_7165c835,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_a_cfb53a06
        => "admin.catalog.attributes.create", "catalog.attributes.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_attributes_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_a_1dd43e0f
        => "admin.catalog.attributes.store", "catalog.attributes.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_attributes_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_a_d3f6640a
        => "admin.catalog.attributes.edit", "catalog.attributes.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_attrib_09df777c,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_a_4caa30d0
        => "admin.catalog.attributes.update", "catalog.attributes.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_attrib_01ae99bc,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_a_e3d523c3
        => "admin.catalog.attributes.delete", "catalog.attributes.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_attrib_3052b0c3,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_a_07436591
        => "admin.catalog.attributes.mass_delete", "catalog.attributes.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_families_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_f_065c111d
        => "admin.catalog.families.index", "catalog.families";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_families_create,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_f_c0a497af
        => "admin.catalog.families.create", "catalog.families.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_families_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_f_abcf128a
        => "admin.catalog.families.store", "catalog.families.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_families_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_f_66e5bb8b
        => "admin.catalog.families.edit", "catalog.families.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_families_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_f_214b205d
        => "admin.catalog.families.update", "catalog.families.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_catalog_families_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_catalog_f_4dbfb2c6
        => "admin.catalog.families.delete", "catalog.families.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_cd126135,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_4bd6b62f
        => "admin.customers.customers.index", "customers.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_customers_view,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_98a6c2de
        => "admin.customers.customers.view", "customers.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_0bcfb69d,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_9c91c2be
        => "admin.customers.customers.search", "customers.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_237f9ec4,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_1b9d1bb9
        => "admin.customers.customers.cart.items", "customers.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_77a8a28e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_c0344e99
        => "admin.customers.customers.compare.items", "customers.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_8b3ce305,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_61b2767d
        => "admin.customers.customers.wishlist.items", "customers.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_685a7b83,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_5f83ff4f
        => "admin.customers.customers.orders.recent_items", "customers.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_5ef04410,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_a94c2d53
        => "admin.customers.customers.store", "customers.customers.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_4fe6baed,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_bd6493c0
        => "admin.customers.customers.update", "customers.customers.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_3f8a53c0,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_edde9a14
        => "admin.customers.customers.mass_update", "customers.customers.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_1ed55a6e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_2b60b82a
        => "admin.customers.customers.cart.items.delete", "customers.customers.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_e70e27b7,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_8c6fd583
        => "admin.customers.customers.compare.items.delete", "customers.customers.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_77b0b935,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_7ea9437c
        => "admin.customers.customers.wishlist.items.delete", "customers.customers.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_a93d87f5,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_699ae769
        => "admin.customers.customers.delete", "customers.customers.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_98143530,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_b36554a6
        => "admin.customers.customers.mass_delete", "customers.customers.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_f3e1ed06,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_e78e2430
        => "admin.customers.customers.login_as_customer", "customers.customers.login_as_customer";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_47648c48,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_e5ddcc88
        => "admin.customers.customers.addresses.index", "customers.addresses";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_d1ebc5a2,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_ef1ca91c
        => "admin.customers.customers.addresses.store", "customers.addresses.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_3e7c38f9,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_1663bfba
        => "admin.customers.customers.addresses.update", "customers.addresses.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_09c1937c,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_4ecc082d
        => "admin.customers.customers.addresses.set_default", "customers.addresses.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_1b766072,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_fad21aa8
        => "admin.customers.customers.addresses.delete", "customers.addresses.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customer_note_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customer_note_store
        => "admin.customer.note.store", "customers.note";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_groups_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_86f75e01
        => "admin.customers.groups.index", "customers.groups";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_groups_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_0326034a
        => "admin.customers.groups.store", "customers.groups.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_groups_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_d916b80d
        => "admin.customers.groups.update", "customers.groups.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_groups_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_5891f02a
        => "admin.customers.groups.delete", "customers.groups.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_4f6b08c1,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_ba996f0a
        => "admin.customers.customers.review.index", "customers.reviews";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_c2e857a6,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_672acb03
        => "admin.customers.customers.review.edit", "customers.reviews.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_335f84c9,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_4bde815c
        => "admin.customers.customers.review.update", "customers.reviews.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_5d71766b,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_3adf0ee8
        => "admin.customers.customers.review.mass_update", "customers.reviews.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_b3289a10,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_d343dfd1
        => "admin.customers.customers.review.delete", "customers.reviews.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_cust_58914cb1,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_7c580f16
        => "admin.customers.customers.review.mass_delete", "customers.reviews.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_gdpr_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_d0772711
        => "admin.customers.gdpr.index", "customers.gdpr_requests";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_gdpr_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_gdpr_edit
        => "admin.customers.gdpr.edit", "customers.gdpr_requests.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_gdpr_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_07357367
        => "admin.customers.gdpr.update", "customers.gdpr_requests.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_customers_gdpr_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_customers_abe7982c
        => "admin.customers.gdpr.delete", "customers.gdpr_requests.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_8c7aabf2,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_f5676565
        => "admin.marketing.promotions.cart_rules.index", "marketing.promotions.cart_rules";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_08f68edf,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_13aeae16
        => "admin.marketing.promotions.cart_rules.coupons.index", "marketing.promotions.cart_rules";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_5fac83b8,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_f47a135a
        => "admin.marketing.promotions.cart_rules.create", "marketing.promotions.cart_rules.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_58c377a4,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_0948008b
        => "admin.marketing.promotions.cart_rules.store", "marketing.promotions.cart_rules.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_63f1ab94,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_111999e2
        => "admin.marketing.promotions.cart_rules.copy", "marketing.promotions.cart_rules.copy";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_e15f81bc,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_6a1d1162
        => "admin.marketing.promotions.cart_rules.edit", "marketing.promotions.cart_rules.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_0c8eded3,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_a398d668
        => "admin.marketing.promotions.cart_rules.update", "marketing.promotions.cart_rules.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_d55064a6,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_11508b3b
        => "admin.marketing.promotions.cart_rules.coupons.store", "marketing.promotions.cart_rules.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_6e96d5b1,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_a87a2610
        => "admin.marketing.promotions.cart_rules.coupons.delete", "marketing.promotions.cart_rules.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_7c191ae5,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_a72eb69d
        => "admin.marketing.promotions.cart_rules.coupons.mass_delete", "marketing.promotions.cart_rules.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_8238af9e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_baacd0b6
        => "admin.marketing.promotions.cart_rules.delete", "marketing.promotions.cart_rules.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_2789db55,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_d576fb83
        => "admin.marketing.promotions.catalog_rules.index", "marketing.promotions.catalog_rules";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_c92908fa,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_72b4e00a
        => "admin.marketing.promotions.catalog_rules.create", "marketing.promotions.catalog_rules.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_13937a22,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_60bbd788
        => "admin.marketing.promotions.catalog_rules.store", "marketing.promotions.catalog_rules.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_bcb64f48,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_d610fd25
        => "admin.marketing.promotions.catalog_rules.edit", "marketing.promotions.catalog_rules.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_e10d0eb9,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_ea7c6996
        => "admin.marketing.promotions.catalog_rules.update", "marketing.promotions.catalog_rules.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_prom_4ebfbde3,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_d8c4fb78
        => "admin.marketing.promotions.catalog_rules.delete", "marketing.promotions.catalog_rules.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_63c0e5e6,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_ed65f318
        => "admin.marketing.communications.email_templates.index", "marketing.communications.email_templates";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_ea8c1b2c,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_4fc64379
        => "admin.marketing.communications.email_templates.create", "marketing.communications.email_templates.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_03bdff71,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_46c1abcc
        => "admin.marketing.communications.email_templates.store", "marketing.communications.email_templates.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_c6db4cb0,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_fa9ac5f7
        => "admin.marketing.communications.email_templates.edit", "marketing.communications.email_templates.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_4b0afa54,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_210f81cc
        => "admin.marketing.communications.email_templates.update", "marketing.communications.email_templates.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_bc0df6a0,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_a7273e59
        => "admin.marketing.communications.email_templates.delete", "marketing.communications.email_templates.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_7f8e8976,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_ebd043ab
        => "admin.marketing.communications.events.index", "marketing.communications.events";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_79f658d4,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_3c107d7c
        => "admin.marketing.communications.events.store", "marketing.communications.events.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_1a7fbd1a,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_dfcb27d2
        => "admin.marketing.communications.events.edit", "marketing.communications.events.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_253787fe,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_c4a8df13
        => "admin.marketing.communications.events.update", "marketing.communications.events.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_21227abe,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_91acd305
        => "admin.marketing.communications.events.delete", "marketing.communications.events.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_d26fbc31,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_f281885c
        => "admin.marketing.communications.campaigns.index", "marketing.communications.campaigns";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_7e5c5f5e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_6924b018
        => "admin.marketing.communications.campaigns.create", "marketing.communications.campaigns.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_63d76459,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_03f44b23
        => "admin.marketing.communications.campaigns.store", "marketing.communications.campaigns.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_21a596c3,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_51ef93ae
        => "admin.marketing.communications.campaigns.edit", "marketing.communications.campaigns.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_c92fd028,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_19631e97
        => "admin.marketing.communications.campaigns.update", "marketing.communications.campaigns.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_0e225227,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_dd7098fb
        => "admin.marketing.communications.campaigns.delete", "marketing.communications.campaigns.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_0f3a57c4,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_3e01cc96
        => "admin.marketing.communications.subscribers.index", "marketing.communications.subscribers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_32cc9500,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_a96cbadb
        => "admin.marketing.communications.subscribers.edit", "marketing.communications.subscribers.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_3fc6cd1e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_12c8b964
        => "admin.marketing.communications.subscribers.update", "marketing.communications.subscribers.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_comm_f6fb9058,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_f6534be6
        => "admin.marketing.communications.subscribers.delete", "marketing.communications.subscribers.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_21fafdef,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_aba03ed7
        => "admin.marketing.search_seo.url_rewrites.index", "marketing.search_seo.url_rewrites";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_fbbe3265,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_40f900ba
        => "admin.marketing.search_seo.url_rewrites.store", "marketing.search_seo.url_rewrites.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_4a0c4101,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_a8469c8d
        => "admin.marketing.search_seo.url_rewrites.update", "marketing.search_seo.url_rewrites.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_d91cb68e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_6cffb39c
        => "admin.marketing.search_seo.url_rewrites.delete", "marketing.search_seo.url_rewrites.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_f50e1e50,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_9b701a60
        => "admin.marketing.search_seo.url_rewrites.mass_delete", "marketing.search_seo.url_rewrites.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_39748d1e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_56fec5ed
        => "admin.marketing.search_seo.search_terms.index", "marketing.search_seo.search_terms";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_b313ac2e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_147b1493
        => "admin.marketing.search_seo.search_terms.store", "marketing.search_seo.search_terms.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_b7576f95,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_72944076
        => "admin.marketing.search_seo.search_terms.update", "marketing.search_seo.search_terms.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_91a93462,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_d47989ff
        => "admin.marketing.search_seo.search_terms.delete", "marketing.search_seo.search_terms.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_4835f411,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_7244450f
        => "admin.marketing.search_seo.search_terms.mass_delete", "marketing.search_seo.search_terms.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_497036de,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_db37efc0
        => "admin.marketing.search_seo.search_synonyms.index", "marketing.search_seo.search_synonyms";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_9f376933,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_22f06832
        => "admin.marketing.search_seo.search_synonyms.store", "marketing.search_seo.search_synonyms.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_48bb64d4,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_17849064
        => "admin.marketing.search_seo.search_synonyms.update", "marketing.search_seo.search_synonyms.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_61b792d0,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_e05520ea
        => "admin.marketing.search_seo.search_synonyms.delete", "marketing.search_seo.search_synonyms.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_88d77f9e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_102e14c2
        => "admin.marketing.search_seo.search_synonyms.mass_delete", "marketing.search_seo.search_synonyms.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_6579afa7,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_e4b09ec0
        => "admin.marketing.search_seo.sitemaps.index", "marketing.search_seo.sitemaps";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_375a2977,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_3f8a1774
        => "admin.marketing.search_seo.sitemaps.store", "marketing.search_seo.sitemaps.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_9a9aa965,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_89867fa5
        => "admin.marketing.search_seo.sitemaps.edit", "marketing.search_seo.sitemaps.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_66b883ac,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_a4e99e87
        => "admin.marketing.search_seo.sitemaps.update", "marketing.search_seo.sitemaps.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_marketing_sear_5cc10444,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_marketing_50483b25
        => "admin.marketing.search_seo.sitemaps.delete", "marketing.search_seo.sitemaps.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_sales_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_2c4aeab4
        => "admin.reporting.sales.index", "reporting.sales";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_sales_stats,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_d3642721
        => "admin.reporting.sales.stats", "reporting.sales";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_sales_view,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_8676729b
        => "admin.reporting.sales.view", "reporting.sales";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_sale_9cf337ab,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_82c12830
        => "admin.reporting.sales.view.stats", "reporting.sales";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_sales_export,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_655bd30b
        => "admin.reporting.sales.export", "reporting.sales";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_cust_56aac647,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_38406bb5
        => "admin.reporting.customers.index", "reporting.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_cust_5a1c5445,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_adff9852
        => "admin.reporting.customers.stats", "reporting.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_customers_view,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_0375154a
        => "admin.reporting.customers.view", "reporting.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_cust_d08b8c6b,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_ed3487b7
        => "admin.reporting.customers.view.stats", "reporting.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_cust_b99acc62,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_d5d8008c
        => "admin.reporting.customers.export", "reporting.customers";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_products_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_bbeab3e8
        => "admin.reporting.products.index", "reporting.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_products_stats,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_dc6a16ee
        => "admin.reporting.products.stats", "reporting.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_products_view,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_b6cc4d55
        => "admin.reporting.products.view", "reporting.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_prod_4891f914,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_b5662fa2
        => "admin.reporting.products.view.stats", "reporting.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_reporting_prod_14c2c659,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_reporting_5c8fc7c2
        => "admin.reporting.products.export", "reporting.products";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_cms_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_cms_index
        => "admin.cms.index", "cms";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_cms_create,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_cms_create
        => "admin.cms.create", "cms.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_cms_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_cms_store
        => "admin.cms.store", "cms.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_cms_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_cms_edit
        => "admin.cms.edit", "cms.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_cms_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_cms_update
        => "admin.cms.update", "cms.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_cms_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_cms_delete
        => "admin.cms.delete", "cms.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_cms_mass_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_cms_mass_delete
        => "admin.cms.mass_delete", "cms.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_users_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_c2d59863
        => "admin.settings.users.index", "settings.users";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_locales_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_39e9a6c6
        => "admin.settings.locales.index", "settings.locales";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_locales_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_6911681c
        => "admin.settings.locales.store", "settings.locales.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_locales_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_69649153
        => "admin.settings.locales.edit", "settings.locales.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_locales_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_90d74635
        => "admin.settings.locales.update", "settings.locales.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_locales_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_b4d6fb6d
        => "admin.settings.locales.delete", "settings.locales.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_curre_090880bc,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_68990a9a
        => "admin.settings.currencies.index", "settings.currencies";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_curre_d23a8e79,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_bd406846
        => "admin.settings.currencies.store", "settings.currencies.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_currencies_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_6c8c3ea9
        => "admin.settings.currencies.edit", "settings.currencies.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_curre_c58866a7,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_50520f05
        => "admin.settings.currencies.update", "settings.currencies.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_curre_df887817,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_f5154fc8
        => "admin.settings.currencies.delete", "settings.currencies.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_curre_8659d597,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_2ebea7f0
        => "admin.settings.currencies.mass_delete", "settings.currencies.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_excha_e2e53c79,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_80612759
        => "admin.settings.exchange_rates.index", "settings.exchange_rates";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_excha_f4d440b2,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_8f539195
        => "admin.settings.exchange_rates.store", "settings.exchange_rates.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_excha_170b81ff,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_4b95f40d
        => "admin.settings.exchange_rates.edit", "settings.exchange_rates.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_excha_263ca8c0,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_404aef8a
        => "admin.settings.exchange_rates.update", "settings.exchange_rates.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_excha_cf625d93,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_5e6a97fe
        => "admin.settings.exchange_rates.update_rates", "settings.exchange_rates.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_excha_a29b108c,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_133e48b8
        => "admin.settings.exchange_rates.delete", "settings.exchange_rates.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_inven_4f9307f8,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_554342a3
        => "admin.settings.inventory_sources.index", "settings.inventory_sources";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_inven_ef45e040,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_b6656c78
        => "admin.settings.inventory_sources.create", "settings.inventory_sources.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_inven_b31d8123,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_cd30fc6f
        => "admin.settings.inventory_sources.store", "settings.inventory_sources.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_inven_911a66e1,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_54676de5
        => "admin.settings.inventory_sources.edit", "settings.inventory_sources.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_inven_a21334f9,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_75eba878
        => "admin.settings.inventory_sources.update", "settings.inventory_sources.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_inven_9dec48fd,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_26afca2a
        => "admin.settings.inventory_sources.delete", "settings.inventory_sources.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_channels_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_e980e3eb
        => "admin.settings.channels.index", "settings.channels";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_channels_create,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_d2cb888f
        => "admin.settings.channels.create", "settings.channels.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_channels_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_c5debd43
        => "admin.settings.channels.store", "settings.channels.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_channels_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_68866047
        => "admin.settings.channels.edit", "settings.channels.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_channels_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_65e7ba92
        => "admin.settings.channels.update", "settings.channels.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_channels_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_c7cc74e9
        => "admin.settings.channels.delete", "settings.channels.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_users_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_7244f420
        => "admin.settings.users.store", "settings.users.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_users_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_users_edit
        => "admin.settings.users.edit", "settings.users.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_users_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_2d1f8568
        => "admin.settings.users.update", "settings.users.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_users_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_4a469981
        => "admin.settings.users.delete", "settings.users.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_roles_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_56b808a6
        => "admin.settings.roles.index", "settings.roles";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_roles_create,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_b294bb5a
        => "admin.settings.roles.create", "settings.roles.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_roles_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_a0163c1d
        => "admin.settings.roles.store", "settings.roles.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_roles_edit,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_roles_edit
        => "admin.settings.roles.edit", "settings.roles.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_roles_update,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_2ab38e88
        => "admin.settings.roles.update", "settings.roles.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_roles_delete,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_323fcd91
        => "admin.settings.roles.delete", "settings.roles.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_taxes_7cb0f148,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_1156baa9
        => "admin.settings.taxes.categories.index", "settings.taxes.tax_categories";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_taxes_b2e8f8a9,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_db32742b
        => "admin.settings.taxes.categories.store", "settings.taxes.tax_categories.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_taxes_5c290545,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_cbdee9a9
        => "admin.settings.taxes.categories.edit", "settings.taxes.tax_categories.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_taxes_784d1761,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_f3dfaec2
        => "admin.settings.taxes.categories.update", "settings.taxes.tax_categories.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_taxes_5a31ed17,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_ba151df4
        => "admin.settings.taxes.categories.delete", "settings.taxes.tax_categories.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_taxes_d9e65e61,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_b1a223c6
        => "admin.settings.taxes.rates.index", "settings.taxes.tax_rates";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_taxes_dfcb6efc,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_34c6998b
        => "admin.settings.taxes.rates.create", "settings.taxes.tax_rates.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_taxes_3a25ba83,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_4bb43f27
        => "admin.settings.taxes.rates.store", "settings.taxes.tax_rates.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_taxes_29b583f7,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_713311fb
        => "admin.settings.taxes.rates.edit", "settings.taxes.tax_rates.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_taxes_159c7814,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_f7060001
        => "admin.settings.taxes.rates.update", "settings.taxes.tax_rates.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_taxes_ade56481,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_3396709b
        => "admin.settings.taxes.rates.delete", "settings.taxes.tax_rates.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_afb0306f,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_16329482
        => "admin.settings.data_transfer.imports.index", "settings.data_transfer.imports";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_4c2fbe67,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_4ef2109c
        => "admin.settings.data_transfer.imports.create", "settings.data_transfer.imports.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_5cb1ebdc,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_2b56fe47
        => "admin.settings.data_transfer.imports.store", "settings.data_transfer.imports.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_51f31299,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_3299f439
        => "admin.settings.data_transfer.imports.edit", "settings.data_transfer.imports.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_c1aaa688,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_5b6dc86d
        => "admin.settings.data_transfer.imports.update", "settings.data_transfer.imports.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_a5b35c66,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_c76a1e54
        => "admin.settings.data_transfer.imports.delete", "settings.data_transfer.imports.delete";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_919edff9,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_afed2cc6
        => "admin.settings.data_transfer.imports.import", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_a46555f8,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_be94ca20
        => "admin.settings.data_transfer.imports.validate", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_0fd5e989,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_645d9ba0
        => "admin.settings.data_transfer.imports.validate_chunk", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_31105ff7,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_0118f5bf
        => "admin.settings.data_transfer.imports.validate_queued", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_22fc31d7,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_4c7dd3a7
        => "admin.settings.data_transfer.imports.validate_status", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_eb29a634,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_246066f8
        => "admin.settings.data_transfer.imports.download_images", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_f77a9a59,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_bb923cbb
        => "admin.settings.data_transfer.imports.download_images_queued", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_e0fa032f,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_7ba33eb6
        => "admin.settings.data_transfer.imports.download_images_status", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_1aaa6b82,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_8cd7e85a
        => "admin.settings.data_transfer.imports.start", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_f611c2be,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_73f6227a
        => "admin.settings.data_transfer.imports.link", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_d5bb49d3,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_5835c96e
        => "admin.settings.data_transfer.imports.index_data", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_054c8648,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_5774620f
        => "admin.settings.data_transfer.imports.stats", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_2b7ed766,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_f8452ae5
        => "admin.settings.data_transfer.imports.download", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_58893cc1,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_97975e70
        => "admin.settings.data_transfer.imports.download_error_report", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_1e8ae5fb,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_3f0ed3e2
        => "admin.settings.data_transfer.imports.download_sample", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_settings_data_a6c8b31f,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_settings_c17a836c
        => "admin.settings.data_transfer.imports.download_sample_zip", "settings.data_transfer.imports.import";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_configuration_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_configuration_index
        => "admin.configuration.index", "configuration";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_configuration_store,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_configuration_store
        => "admin.configuration.store", "configuration";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_configuration_search,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_configura_34d635b7
        => "admin.configuration.search", "configuration";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_configuration_download,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_configura_9cf5b9b1
        => "admin.configuration.download", "configuration";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_configuration_fd5d2c55,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_configura_4d949f8e
        => "admin.configuration.cache_management.execute", "configuration";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_configuration_38505d9d,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_configura_eef46c0d
        => "admin.configuration.search_engines.test_connection", "configuration";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_configuration_09920829,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_configura_b006b323
        => "admin.configuration.file_management.sync_status", "configuration";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_configuration_09e76855,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_configura_2a1cd52d
        => "admin.configuration.file_management.sync", "configuration";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_themes_index,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_ac6b2fca
        => "admin.appearance.themes.index", "appearance.themes";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_themes_impact,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_843799d9
        => "admin.appearance.themes.impact", "appearance.themes.activate";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_the_c46659c4,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_a7100500
        => "admin.appearance.themes.activate", "appearance.themes.activate";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_921f1fb6,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_a201ac2b
        => "admin.appearance.sections.index", "appearance.sections";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_aa012b8f,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_dc5f93c5
        => "admin.appearance.sections.store", "appearance.sections.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_4410a715,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_242844e9
        => "admin.appearance.sections.duplicate", "appearance.sections.create";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_8b49803a,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_092abae4
        => "admin.appearance.sections.update", "appearance.sections.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_4ca75609,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_75d1645c
        => "admin.appearance.sections.status", "appearance.sections.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_39f38180,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_32aac567
        => "admin.appearance.sections.draft", "appearance.sections.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_7bdca28c,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_87ca9483
        => "admin.appearance.sections.publish", "appearance.sections.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_d502d47b,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_1f5064d9
        => "admin.appearance.sections.discard", "appearance.sections.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_036336e0,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_349233a0
        => "admin.appearance.sections.reorder", "appearance.sections.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_e61a1e2e,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_c98fee35
        => "admin.appearance.sections.media", "appearance.sections.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_bbf01de9,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_962141da
        => "admin.appearance.sections.fields", "appearance.sections.edit";
    should_deny_an_admin_holding_every_permission_except_the_one_governing_the_route__dataset_admin_appearance_sec_c82c5d91,
    should_not_deny_an_admin_holding_the_permission_governing_the_route_and_its_ancestors__dataset_admin_appearanc_213d9a1f
        => "admin.appearance.sections.delete", "appearance.sections.delete";
}
