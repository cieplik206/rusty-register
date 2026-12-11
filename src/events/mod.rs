mod core_settings;
mod settings;

pub use core_settings::{
    CurrencyCreated, CurrencyCreating, CurrencyDeleted, CurrencyDeleting, CurrencyUpdated, CurrencyUpdating,
    LocaleCreated, LocaleCreating, LocaleDeleted, LocaleDeleting, LocaleUpdated, LocaleUpdating,
};
pub use settings::*;

use laravel::event::Event;

use crate::models::catalog_rule::CatalogRule;
use crate::models::category::Category;
use crate::models::customer::{Customer, CustomerGroup, CustomerNote};
use crate::models::data_transfer::ImportBatch;
use crate::models::product::{Product, ProductReview};
use crate::models::sales::Invoice;
use crate::models::sales::{Order, OrderComment, OrderItem, Refund, Shipment};
use crate::models::theme::Section;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}

/// Bagisto's `catalog.product.update.after`: a product, its attribute values, inventories or
/// links changed. Bagisto's listeners reindex the product (flat, inventory, price and search
/// indices), reindex its catalog rule prices, record its Omnibus price and flush the cached pages
/// and catalog responses that show it.
#[derive(Event)]
pub struct ProductUpdated {
    pub product: Product,
}

/// Bagisto's `promotions.catalog_rule.update.after`: a catalog rule was saved with its channels and
/// customer groups, so its price indices are due.
#[derive(Event)]
pub struct CatalogRuleUpdated {
    pub catalog_rule: CatalogRule,
}

/// Bagisto's `promotions.catalog_rule.delete.before`: a catalog rule is about to be deleted, so
/// the products it priced are due a reindex.
#[derive(Event)]
pub struct CatalogRuleDeleting {
    pub catalog_rule_id: u32,
}

/// Prettus' `RepositoryEntityUpdated` fired by the `ChannelRepository`: a channel was saved, so
/// what was cached for it, such as its pinned image theme, is stale.
#[derive(Event)]
pub struct ChannelUpdated {
    pub channel: crate::models::core::Channel,
}

/// Bagisto's `catalog.product.create.after`: a product was created.
#[derive(Event)]
pub struct ProductCreated {
    pub product: Product,
}

/// Bagisto's `catalog.product.delete.before`: the product is about to be deleted.
#[derive(Event)]
pub struct ProductDeleting {
    pub product_id: u32,
}

/// Bagisto's `catalog.category.create.after`: a category was created.
#[derive(Event)]
pub struct CategoryCreated {
    pub category: Category,
}

/// Bagisto's `catalog.category.update.after`: a category was updated.
#[derive(Event)]
pub struct CategoryUpdated {
    pub category: Category,
}

/// Bagisto's `catalog.category.delete.before`: the category is about to be deleted.
#[derive(Event)]
pub struct CategoryDeleting {
    pub category_id: u32,
}

/// Bagisto's `catalog.product.price.reindex.after`: the price indices of the products, or of every
/// product when the list is empty, were rebuilt.
#[derive(Event)]
pub struct ProductPricesReindexed {
    pub product_ids: Vec<u32>,
}

/// Bagisto's `promotions.catalog_rule.reindex.after`: the catalog rule prices of the products were
/// rebuilt.
#[derive(Event)]
pub struct CatalogRulePricesReindexed {
    pub product_ids: Vec<u32>,
}

/// Bagisto's `customer.review.create.before`: a shopper is about to review the product.
#[derive(Event)]
pub struct ReviewCreating {
    pub product_id: u32,
}

/// Bagisto's `customer.review.create.after`: a shopper reviewed a product.
#[derive(Event)]
pub struct ReviewCreated {
    pub review: ProductReview,
}

/// Bagisto's `customer.review.update.after`: an admin updated a product review.
#[derive(Event)]
pub struct ReviewUpdated {
    pub review: ProductReview,
}

/// Bagisto's `customer.review.delete.before`: the product review is about to be deleted.
#[derive(Event)]
pub struct ReviewDeleting {
    pub review_id: u32,
}

/// Bagisto's `checkout.order.save.after`: an order was placed.
#[derive(Event)]
pub struct OrderSaved {
    pub order: Order,
}

/// Bagisto's `checkout.order.save.before`: an order is about to be placed from this data
/// (`OrderResource` of the cart).
#[derive(Event)]
pub struct OrderSaving {
    pub data: serde_json::Value,
}

/// Bagisto's `checkout.order.orderitem.save.before`: an order item is about to be created from
/// this data.
#[derive(Event)]
pub struct OrderItemSaving {
    pub data: serde_json::Value,
}

/// Bagisto's `checkout.order.orderitem.save.after`: an order item was created with its children,
/// its stock, options and downloadable links.
#[derive(Event)]
pub struct OrderItemSaved {
    pub order_item: OrderItem,
}

/// Bagisto's `sales.order.cancel.before`: the order is about to be canceled.
#[derive(Event)]
pub struct OrderCanceling {
    pub order: Order,
}

/// Bagisto's `sales.order.update-status.before`: the order is about to move to a new status.
#[derive(Event)]
pub struct OrderStatusUpdating {
    pub order: Order,
}

/// Bagisto's `sales.order.update-status.after`: the order moved to a new status. The admin panel
/// is told of it.
#[derive(Event)]
pub struct OrderStatusUpdated {
    pub order: Order,
}

/// Bagisto's `sales.order.comment.create.before`: an admin is about to comment on an order.
#[derive(Event)]
pub struct OrderCommentCreating;

/// Bagisto's `sales.invoice.save.before`: an invoice of the order is about to be created.
#[derive(Event)]
pub struct InvoiceSaving {
    pub order_id: u32,
}

/// Bagisto's `sales.shipment.save.before`: a shipment of the order is about to be created.
#[derive(Event)]
pub struct ShipmentSaving {
    pub order_id: u32,
}

/// Bagisto's `sales.refund.save.before`: a refund of the order is about to be created.
#[derive(Event)]
pub struct RefundSaving {
    pub order_id: u32,
}

/// Bagisto's `booking_product.booking.save.before`: the order's booking item is about to be booked.
#[derive(Event)]
pub struct BookingSaving {
    pub order_item: OrderItem,
}

/// Bagisto's `booking_product.booking.save.after`: a booking was made for an order's booking item.
#[derive(Event)]
pub struct BookingSaved {
    pub booking: crate::models::booking_product::Booking,
}

/// Bagisto's `sales.order.cancel.after`: an order was canceled.
#[derive(Event)]
pub struct OrderCanceled {
    pub order: Order,
}

/// Bagisto's `data_transfer.imports.batch.indexing.after`: an import batch's products were
/// indexed.
#[derive(Event)]
pub struct ImportBatchIndexed {
    pub batch: ImportBatch,
}

/// Bagisto's `sales.order.comment.create.after`: an admin commented on an order.
#[derive(Event)]
pub struct OrderCommentCreated {
    pub comment: OrderComment,
}

/// Bagisto's `sales.invoice.save.after`: an invoice was created.
#[derive(Event)]
pub struct InvoiceSaved {
    pub invoice: Invoice,
}

/// Bagisto's `sales.shipment.save.after`: a shipment was created.
#[derive(Event)]
pub struct ShipmentSaved {
    pub shipment: Shipment,
}

/// Bagisto's `sales.refund.save.after`: a refund was saved.
#[derive(Event)]
pub struct RefundSaved {
    pub refund: Refund,
}

/// Bagisto's `catalog.attribute.create.before`: an attribute is about to be created.
#[derive(Event)]
pub struct AttributeCreating {}

/// Bagisto's `catalog.attribute.create.after`: an attribute was created.
#[derive(Event)]
pub struct AttributeCreated {
    pub attribute: crate::models::attribute::Attribute,
}

/// Bagisto's `catalog.attribute.update.before`: the attribute of this id is about to be updated.
#[derive(Event)]
pub struct AttributeUpdating {
    pub id: u32,
}

/// Bagisto's `catalog.attribute.update.after`: an attribute was updated.
#[derive(Event)]
pub struct AttributeUpdated {
    pub attribute: crate::models::attribute::Attribute,
}

/// Bagisto's `catalog.attribute.delete.before`: the attribute of this id is about to be deleted.
#[derive(Event)]
pub struct AttributeDeleting {
    pub id: u32,
}

/// Bagisto's `catalog.attribute.delete.after`: the attribute of this id was deleted.
#[derive(Event)]
pub struct AttributeDeleted {
    pub id: u32,
}

/// Bagisto's `catalog.attribute_family.create.before`: an attribute family is about to be created.
#[derive(Event)]
pub struct AttributeFamilyCreating {}

/// Bagisto's `catalog.attribute_family.create.after`: an attribute family was created.
#[derive(Event)]
pub struct AttributeFamilyCreated {
    pub attribute_family: crate::models::attribute::AttributeFamily,
}

/// Bagisto's `catalog.attribute_family.update.before`: the attribute family of this id is about to
/// be updated.
#[derive(Event)]
pub struct AttributeFamilyUpdating {
    pub id: u32,
}

/// Bagisto's `catalog.attribute_family.update.after`: an attribute family was updated.
#[derive(Event)]
pub struct AttributeFamilyUpdated {
    pub attribute_family: crate::models::attribute::AttributeFamily,
}

/// Bagisto's `catalog.attribute_family.delete.before`: the attribute family of this id is about to
/// be deleted.
#[derive(Event)]
pub struct AttributeFamilyDeleting {
    pub id: u32,
}

/// Bagisto's `catalog.attribute_family.delete.after`: the attribute family of this id was deleted.
#[derive(Event)]
pub struct AttributeFamilyDeleted {
    pub id: u32,
}

/// Bagisto's `catalog.category.create.before`: a category is about to be created.
#[derive(Event)]
pub struct CategoryCreating {}

/// Bagisto's `catalog.category.update.before`: the category of this id is about to be updated.
#[derive(Event)]
pub struct CategoryUpdating {
    pub id: u32,
}

/// Bagisto's `catalog.category.delete.after`: the category of this id was deleted.
#[derive(Event)]
pub struct CategoryDeleted {
    pub id: u32,
}

/// Bagisto's `catalog.categories.mass-update.before`: the status of the category of this id is
/// about to change.
#[derive(Event)]
pub struct CategoryMassUpdating {
    pub id: u32,
}

/// Bagisto's `catalog.categories.mass-update.after`: the category's status changed.
#[derive(Event)]
pub struct CategoryMassUpdated {
    pub category: Category,
}

/// Bagisto's `products.datagrid.sync`: the admin asked the products datagrid to sync.
#[derive(Event)]
pub struct ProductsDatagridSync {
    pub sync: bool,
}

/// Bagisto's `catalog.product.create.before`: a product is about to be created.
#[derive(Event)]
pub struct ProductCreating {}

/// Bagisto's `catalog.product.update.before`: the product of this id is about to be updated.
#[derive(Event)]
pub struct ProductUpdating {
    pub id: u32,
}

/// Bagisto's `catalog.product.delete.after`: the product of this id was deleted.
#[derive(Event)]
pub struct ProductDeleted {
    pub product_id: u32,
}

/// Bagisto's `core.channel.update.before`: the channel of this id is about to be updated.
#[derive(Event)]
pub struct ChannelUpdating {
    pub id: u32,
}

/// Bagisto's `section.create.before`: a section is about to be created or duplicated.
#[derive(Event)]
pub struct SectionCreating {}

/// Bagisto's `section.create.after`: a section was created or duplicated.
#[derive(Event)]
pub struct SectionCreated {
    pub section: Section,
}

/// Bagisto's `section.update.before`: the section of this id is about to be updated, as
/// publishing its draft does.
#[derive(Event)]
pub struct SectionUpdating {
    pub id: u32,
}

/// Bagisto's `section.update.after`: a section was updated.
#[derive(Event)]
pub struct SectionUpdated {
    pub section: Section,
}

/// Bagisto's `section.draft.save.before`: a pending edit of the section of this id is about to be
/// saved.
#[derive(Event)]
pub struct SectionDraftSaving {
    pub id: u32,
}

/// Bagisto's `section.draft.save.after`: a pending edit of a section was saved.
#[derive(Event)]
pub struct SectionDraftSaved {
    pub section: Section,
}

/// Bagisto's `section.draft.discard.before`: the pending edits of the section of this id are about
/// to be thrown away.
#[derive(Event)]
pub struct SectionDraftDiscarding {
    pub id: u32,
}

/// Bagisto's `section.draft.discard.after`: the pending edits of a section were thrown away.
#[derive(Event)]
pub struct SectionDraftDiscarded {
    pub section: Section,
}

/// Bagisto's `section.media.upload.before`: a file is about to be uploaded for the section of this
/// id.
#[derive(Event)]
pub struct SectionMediaUploading {
    pub id: u32,
}

/// Bagisto's `section.media.upload.after`: a file was stored for the section of this id: its `path`
/// and `type` (`image` or `video`).
#[derive(Event)]
pub struct SectionMediaUploaded {
    pub id: u32,
    pub path: String,
    pub r#type: String,
}

/// Bagisto's `section.reorder.before`: the sections of these ids are about to be put in this order.
#[derive(Event)]
pub struct SectionReordering {
    pub ids: Vec<u32>,
}

/// Bagisto's `section.reorder.after`: the sections of these ids were put in this order.
#[derive(Event)]
pub struct SectionReordered {
    pub ids: Vec<u32>,
}

/// Bagisto's `customer.customer_group.create.before`: a customer group is about to be created.
#[derive(Event)]
pub struct CustomerGroupCreating;

/// Bagisto's `customer.customer_group.create.after`: a customer group was created.
#[derive(Event)]
pub struct CustomerGroupCreated {
    pub customer_group: CustomerGroup,
}

/// Bagisto's `customer.customer_group.update.before`: the customer group is about to be updated.
#[derive(Event)]
pub struct CustomerGroupUpdating {
    pub customer_group_id: u32,
}

/// Bagisto's `customer.customer_group.update.after`: a customer group was updated.
#[derive(Event)]
pub struct CustomerGroupUpdated {
    pub customer_group: CustomerGroup,
}

/// Bagisto's `customer.customer_group.delete.before`: the customer group is about to be deleted.
#[derive(Event)]
pub struct CustomerGroupDeleting {
    pub customer_group_id: u32,
}

/// Bagisto's `customer.customer_group.delete.after`: the customer group was deleted.
#[derive(Event)]
pub struct CustomerGroupDeleted {
    pub customer_group_id: u32,
}

/// Bagisto's `customer.review.update.before`: the product review is about to be updated.
#[derive(Event)]
pub struct ReviewUpdating {
    pub review_id: u32,
}

/// Bagisto's `customer.review.delete.after`: the product review was deleted.
#[derive(Event)]
pub struct ReviewDeleted {
    pub review_id: u32,
}

/// Bagisto's `sales.invoice.send_duplicate_email`: an admin asked for a copy of the invoice to be
/// mailed to another address.
#[derive(Event)]
pub struct InvoiceDuplicateEmailRequested {
    pub invoice: Invoice,
    pub duplicate_invoice_email: String,
}

/// Bagisto's `section.delete.before`: the section of this id is about to be deleted.
#[derive(Event)]
pub struct SectionDeleting {
    pub id: u32,
}

/// Bagisto's `section.delete.after`: the section of this id was deleted.
#[derive(Event)]
pub struct SectionDeleted {
    pub id: u32,
}

/// Bagisto's `core.configuration.save.before`: the admin is about to save the system
/// configuration.
#[derive(Event)]
pub struct ConfigurationSaving;

/// Bagisto's `core.configuration.save.after`: the admin saved the system configuration.
#[derive(Event)]
pub struct ConfigurationSaved;

/// Bagisto's `customer.create.after`: an admin created the customer. The admin is mailed of it.
#[derive(Event)]
pub struct CustomerCreated {
    pub customer: Customer,
}

/// Bagisto's `customer.update.after`: the customer was updated.
#[derive(Event)]
pub struct CustomerUpdated {
    pub customer: Customer,
}

/// Bagisto's `customer.delete.after`: the customer was deleted.
#[derive(Event)]
pub struct CustomerDeleted {
    pub customer: Customer,
}

/// Bagisto's `customer.note.create.after`: an admin left a note on the customer's account.
#[derive(Event)]
pub struct CustomerNoteCreated {
    pub note: CustomerNote,
}
