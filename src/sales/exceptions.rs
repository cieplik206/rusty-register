//! Port of `packages/Webkul/Sales/src/Exceptions`.

/// Port of `Webkul\Sales\Exceptions\InsufficientInventoryException`: an order item asks for more
/// units than its product has in stock.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct InsufficientInventory(pub String);

/// Port of `Webkul\Sales\Exceptions\InvalidRefundQuantityException`: a refund asks for more of an
/// item than is left to refund.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct InvalidRefundQuantity(pub String);
