//! Port of `Core/tests/Unit/ConcordRouteModelsTest.php`.

use laravel::prelude::Params;
use laravel::testing::prelude::*;

use crate::support::assert_see_text;

/// `Route::middleware('web')->get("concord-route-parameter/{{$parameter}}", fn (string $value) =>
/// $value)` on top of the application's routes, and the test reading it back.
macro_rules! route_parameter_test {
    ($test:ident, $app:ident, $parameter:literal) => {
        fn $app() -> Application {
            app::testing::configure()
                .with_routing(|routing, _| {
                    routing.web(|route| {
                        route.get(
                            concat!("/concord-route-parameter/{", $parameter, "}"),
                            async |Params(value): Params<String>| value,
                        );
                    });
                })
                .create()
        }

        #[laravel::test(app = $app)]
        async fn $test(app: Application) {
            let response = app.get("/concord-route-parameter/hello").await;

            response.assert_ok();
            assert_see_text(&response, "hello");
        }
    };
}

// ============================================================================
// Route Parameters Named After Models
// ============================================================================

route_parameter_test!(
    should_pass_a_route_parameter_named_after_a_model_through_as_a_plain_value__template,
    app_with_template_parameter,
    "template"
);
route_parameter_test!(
    should_pass_a_route_parameter_named_after_a_model_through_as_a_plain_value__product,
    app_with_product_parameter,
    "product"
);
route_parameter_test!(
    should_pass_a_route_parameter_named_after_a_model_through_as_a_plain_value__category,
    app_with_category_parameter,
    "category"
);
route_parameter_test!(
    should_pass_a_route_parameter_named_after_a_model_through_as_a_plain_value__channel,
    app_with_channel_parameter,
    "channel"
);
route_parameter_test!(
    should_pass_a_route_parameter_named_after_a_model_through_as_a_plain_value__order,
    app_with_order_parameter,
    "order"
);
