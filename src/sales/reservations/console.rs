use laravel::console::{Console, command};

/// Ask the stock authority about every reservation that is due, and tell it what became of the orders.
#[command("reservations:reconcile")]
async fn reconcile(
    /// The most reservations to handle in this run.
    #[arg(long, default_value_t = 100)]
    limit: u32,
    /// The id of one order to settle now, due or not.
    #[arg(long)]
    order: Option<u32>,
    /// The `cart` of one reservation to settle now, as `reservations:overdue` lists it.
    #[arg(long, conflicts_with = "order")]
    cart: Option<String>,
) -> laravel::Result<()> {
    match (order, cart) {
        (Some(order_id), _) => super::reconcile(order_id).await,
        (None, Some(cart)) => super::reconcile_cart(&cart).await,
        (None, None) => super::reconcile_due(limit).await.map(|_| ()),
    }
}

/// List the reservations that are past their term or need a person, as JSON lines.
#[command("reservations:overdue")]
async fn overdue(console: &mut Console) -> laravel::Result<()> {
    for reservation in super::overdue().await? {
        console.line(serde_json::to_string(&reservation)?);
    }
    Ok(())
}
