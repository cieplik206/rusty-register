//! Port of `packages/Webkul/Notification/src/Listeners`.

pub mod order {
    //! Port of `Webkul\Notification\Listeners\Order`.

    use laravel::broadcast;
    use laravel::event::{Event, listener};
    use laravel::model::create;
    use serde_json::{Value, json};

    use crate::events::{OrderSaved, OrderStatusUpdated};
    use crate::models::notification::Notification;
    use crate::models::sales::Order;

    /// `CreateOrderNotification` and `UpdateOrderNotification`: broadcast on the
    /// `admin.notifications` private channel, through the `broadcastable` queue.
    const CHANNEL: &str = "admin.notifications";
    const QUEUE: &str = "broadcastable";

    /// Port of `Webkul\Notification\Listeners\Order::createOrder`: records an order notification
    /// for the order and broadcasts it to the admin panel, logging rather than failing when the
    /// broadcaster cannot be reached.
    pub async fn create_order(order: &Order) -> laravel::Result<()> {
        create!(Notification {
            r#type: "order",
            order_id: order.id,
        })
        .await?;

        broadcast_event(
            "create-notification",
            json!({
                "id": order.id,
                "increment_id": order.increment_id,
                "status": order.status,
            }),
        )
        .await;

        Ok(())
    }

    /// Port of `Webkul\Notification\Listeners\Order::updateOrder`: broadcasts the order's new
    /// status to the admin panel, logging rather than failing when the broadcaster cannot be
    /// reached.
    pub async fn update_order(order: &Order) -> laravel::Result<()> {
        broadcast_event(
            "update-notification",
            json!({
                "id": order.id,
                "status": order.status,
            }),
        )
        .await;

        Ok(())
    }

    /// `broadcast($event)`: a failed broadcast is logged, never thrown.
    async fn broadcast_event(name: &str, data: Value) {
        let result = broadcast::private(CHANNEL).send(name, data).on_queue(QUEUE).await;

        if let Err(error) = result {
            tracing::error!("Notification Broadcast Failed: {error}");
        }
    }

    /// `checkout.order.save.after` → `Order::createOrder`.
    #[listener]
    pub async fn create_order_notification(event: Event<OrderSaved>) -> laravel::Result<()> {
        create_order(&event.order).await
    }

    /// `sales.order.update-status.after` → `Order::updateOrder`.
    #[listener]
    pub async fn update_order_notification(event: Event<OrderStatusUpdated>) -> laravel::Result<()> {
        update_order(&event.order).await
    }
}
