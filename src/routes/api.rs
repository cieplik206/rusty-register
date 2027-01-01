use crate::http::handlers::rest::{Op, handle};
use laravel::http::middleware::{LimitBody, Throttle};
use laravel::prelude::*;

pub fn routes(route: &mut Router) {
    route
        .prefix("/v1")
        .middleware(Throttle::per_minute(180).bucket("rr-rest"))
        .group(|route| {
            route
                .post("/oauth/token", async |request: Request| {
                    handle(request, Op::Token).await
                })
                .middleware(Throttle::per_minute(15).bucket("rr-rest-auth"));
            route.get("/shop/products/{product_id}", async |request: Request| {
                handle(request, Op::ShowProduct).await
            });
            route
                .post("/shop/guest-sessions", async |request: Request| {
                    handle(request, Op::IssueGuestSession).await
                })
                .middleware(Throttle::per_minute(15).bucket("rr-rest-auth"));
            route.post("/shop/carts", async |request: Request| {
                handle(request, Op::CreateCart).await
            });
            route.get("/shop/carts/{cart_id}", async |request: Request| {
                handle(request, Op::ShowCart).await
            });
            route.post("/shop/carts/{cart_id}/items", async |request: Request| {
                handle(request, Op::AddCartItem).await
            });
            route.patch("/shop/carts/{cart_id}/items/{item_id}", async |request: Request| {
                handle(request, Op::EditCartItem).await
            });
            route.put("/shop/carts/{cart_id}/coupon", async |request: Request| {
                handle(request, Op::SetCoupon).await
            });
            route.put("/shop/carts/{cart_id}/addresses", async |request: Request| {
                handle(request, Op::SetAddresses).await
            });
            route.get("/shop/carts/{cart_id}/delivery-options", async |request: Request| {
                handle(request, Op::ListDeliveryOptions).await
            });
            route.put("/shop/carts/{cart_id}/delivery", async |request: Request| {
                handle(request, Op::SelectDelivery).await
            });
            route.get("/shop/carts/{cart_id}/payment-options", async |request: Request| {
                handle(request, Op::ListPaymentOptions).await
            });
            route.put("/shop/carts/{cart_id}/payment", async |request: Request| {
                handle(request, Op::SelectPayment).await
            });
            route.get("/shop/carts/{cart_id}/quote", async |request: Request| {
                handle(request, Op::ShowQuote).await
            });
            route.post("/shop/carts/{cart_id}/checkout", async |request: Request| {
                handle(request, Op::PlaceOrder).await
            });
            route.get("/shop/orders/{order_id}", async |request: Request| {
                handle(request, Op::ShowCustomerOrder).await
            });
            route.get("/shop/payment-attempts/{attempt_id}", async |request: Request| {
                handle(request, Op::ShowAttempt).await
            });
            route.get("/admin/orders/{order_id}/transactions", async |request: Request| {
                handle(request, Op::Transactions).await
            });
            route.get(
                "/admin/inventory/variants/{variant_id}/reservations",
                async |request: Request| handle(request, Op::Reservations).await,
            );
            route.get("/admin/operations", async |request: Request| {
                handle(request, Op::Operation).await
            });
            route.get("/admin/orders/{order_id}/shipments", async |request: Request| {
                handle(request, Op::ListShipments).await
            });
            route.post("/admin/orders/{order_id}/preparations", async |request: Request| {
                handle(request, Op::PrepareShipment).await
            });
            route.post("/admin/orders/{order_id}/fulfillment", async |request: Request| {
                handle(request, Op::Advance).await
            });
            route.get("/admin/products", async |request: Request| {
                handle(request, Op::ListProducts).await
            });
            route.get("/admin/products/{product_id}", async |request: Request| {
                handle(request, Op::AdminProduct).await
            });
            route.patch("/admin/products/{product_id}/prices", async |request: Request| {
                handle(request, Op::Price).await
            });
            route.post("/admin/products", async |request: Request| {
                handle(request, Op::CreateProduct).await
            });
            route.patch("/admin/products/{product_id}", async |request: Request| {
                handle(request, Op::UpdateProduct).await
            });
            route.post("/admin/products/{product_id}/variants", async |request: Request| {
                handle(request, Op::CreateVariants).await
            });
            route.put("/admin/products/{product_id}/categories", async |request: Request| {
                handle(request, Op::SetCategories).await
            });
            route.put("/admin/products/{product_id}/visibility", async |request: Request| {
                handle(request, Op::SetVisibility).await
            });
            route
                .post("/admin/products/{product_id}/images", async |request: Request| {
                    handle(request, Op::AddImage).await
                })
                .middleware(LimitBody::megabytes(12));
            route.put("/admin/products/{product_id}/images", async |request: Request| {
                handle(request, Op::ArrangeImages).await
            });
            route.get("/admin/categories", async |request: Request| {
                handle(request, Op::ListCategories).await
            });
            route.get("/admin/attribute-families", async |request: Request| {
                handle(request, Op::ListFamilies).await
            });
            route.get(
                "/admin/attribute-families/{family_id}/attributes",
                async |request: Request| handle(request, Op::ListFamilyAttributes).await,
            );
            route.post("/admin/attributes/{attribute_id}/options", async |request: Request| {
                handle(request, Op::CreateOption).await
            });
            route.get("/admin/tax-categories", async |request: Request| {
                handle(request, Op::ListTaxCategories).await
            });
            route.get("/admin/customer-groups", async |request: Request| {
                handle(request, Op::ListCustomerGroups).await
            });
            route.get("/admin/orders/{order_id}/returns", async |request: Request| {
                handle(request, Op::ListReturns).await
            });
            route.post("/admin/orders/{order_id}/return-decisions", async |request: Request| {
                handle(request, Op::ReturnDecision).await
            });
            route.post("/admin/orders/{order_id}/restocks", async |request: Request| {
                handle(request, Op::Restock).await
            });
            route.get("/admin/orders", async |request: Request| {
                handle(request, Op::ListOrders).await
            });
            route.get("/admin/orders/{order_id}", async |request: Request| {
                handle(request, Op::ShowOrder).await
            });
            route.get("/admin/orders/{order_id}/contact", async |request: Request| {
                handle(request, Op::ShowContact).await
            });
            route.post("/admin/orders/{order_id}/cancellations", async |request: Request| {
                handle(request, Op::CancelLines).await
            });
            route.post("/admin/orders/{order_id}/shipments", async |request: Request| {
                handle(request, Op::ShipLines).await
            });
            route.post("/admin/orders/{order_id}/invoices", async |request: Request| {
                handle(request, Op::InvoiceLines).await
            });
            route.get("/admin/inventory/items", async |request: Request| {
                handle(request, Op::ListInventory).await
            });
            route.get("/admin/inventory/items/{item_id}", async |request: Request| {
                handle(request, Op::ShowSourceItem).await
            });
            route.patch("/admin/inventory/items/{item_id}", async |request: Request| {
                handle(request, Op::CountSourceItem).await
            });
            route.post(
                "/admin/inventory/items/{item_id}/movements",
                async |request: Request| handle(request, Op::AdjustSourceItem).await,
            );
            route.get(
                "/admin/inventory/availability/{variant_id}",
                async |request: Request| handle(request, Op::ShowAvailability).await,
            );
            route.post("/admin/change-cursors", async |request: Request| {
                handle(request, Op::StartFeed).await
            });
            route.get("/admin/changes", async |request: Request| {
                handle(request, Op::ListChanges).await
            });
            route.get(
                "/admin/orders/{order_id}/{kind}/{document_id}",
                async |request: Request| handle(request, Op::ShowDocument).await,
            );
            route.get(
                "/admin/inventory/items/{item_id}/movements/{movement_id}",
                async |request: Request| handle(request, Op::ShowMovement).await,
            );
        });
    route.fallback(async || laravel::abort(404));
}
