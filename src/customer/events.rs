//! The events of the customer package: the account (`customer.create.*`, `customer.registration.*`,
//! `customer.password.*`, `customer.update.*`) and the wishlist (`customer.wishlist.*`).

use laravel::event::Event;

use laravel::session::Session;

use crate::models::core::SubscribersList;
use crate::models::customer::{CompareItem, Customer, CustomerAddress, Wishlist};
use crate::models::gdpr::GDPRDataRequest;

/// `customer.wishlist.create.before`: a product is about to be added to the wishlist.
#[derive(Event)]
pub struct WishlistItemCreating {
    pub product_id: u32,
}

/// `customer.wishlist.create.after`: a product was added to the wishlist.
#[derive(Event)]
pub struct WishlistItemCreated {
    pub item: Wishlist,
}

/// `customer.wishlist.update.before`: a wishlist row is about to be updated.
#[derive(Event)]
pub struct WishlistItemUpdating {
    pub product_id: u32,
}

/// `customer.wishlist.update.after`: a wishlist row was updated.
#[derive(Event)]
pub struct WishlistItemUpdated {
    pub item: Wishlist,
}

/// `customer.wishlist.delete.before`: a wishlist row is about to be deleted.
#[derive(Event)]
pub struct WishlistItemDeleting {
    pub item_id: u32,
}

/// `customer.wishlist.delete.after`: a wishlist row was deleted.
#[derive(Event)]
pub struct WishlistItemDeleted {
    pub item_id: u32,
}

/// `customer.create.after`: a customer account was created.
#[derive(Event)]
pub struct CustomerCreated {
    pub customer: Customer,
}

/// `customer.registration.after`: a customer signed up on the storefront.
#[derive(Event)]
pub struct CustomerRegistered {
    pub customer: Customer,
}

/// `customer.password.update.after`: a customer changed their password.
#[derive(Event)]
pub struct CustomerPasswordUpdated {
    pub customer: Customer,
}

/// `customer.update.after`: a customer's account was updated.
#[derive(Event)]
pub struct CustomerUpdated {
    pub customer: Customer,
}

/// `customer.wishlist.move-to-cart.before`: the wishlist row of this id is about to move to the
/// cart.
#[derive(Event)]
pub struct WishlistItemMovingToCart {
    pub item_id: u32,
}

/// `customer.wishlist.move-to-cart.after`: the wishlist row of this id was moved to the cart, or
/// could not be.
#[derive(Event)]
pub struct WishlistItemMovedToCart {
    pub item_id: u32,
}

/// `customer.wishlist.delete-all.before`: the customer's wishlist is about to be emptied.
#[derive(Event)]
pub struct WishlistDeletingAll;

/// `customer.wishlist.delete-all.after`: the customer's wishlist was emptied.
#[derive(Event)]
pub struct WishlistDeletedAll;

/// `customer.compare.create.before`: a product is about to be added to the compare list.
#[derive(Event)]
pub struct CompareItemCreating;

/// `customer.compare.create.after`: a product was added to the compare list.
#[derive(Event)]
pub struct CompareItemCreated {
    pub item: CompareItem,
}

/// `customer.compare.delete.before`: the product is about to leave the compare list.
#[derive(Event)]
pub struct CompareItemDeleting {
    pub product_id: i64,
}

/// `customer.compare.delete.after`: the product left the compare list.
#[derive(Event)]
pub struct CompareItemDeleted {
    pub product_id: i64,
}

/// `customer.compare.delete-all.before`: the compare list is about to be emptied.
#[derive(Event)]
pub struct CompareDeletingAll;

/// `customer.compare.delete-all.after`: the compare list was emptied.
#[derive(Event)]
pub struct CompareDeletedAll;

/// `customer.addresses.create.before`: an address is about to be added to the address book.
#[derive(Event)]
pub struct CustomerAddressCreating;

/// `customer.addresses.create.after`: an address was added to the address book.
#[derive(Event)]
pub struct CustomerAddressCreated {
    pub address: CustomerAddress,
}

/// `customer.addresses.update.before`: the address of this id is about to be updated.
#[derive(Event)]
pub struct CustomerAddressUpdating {
    pub id: Option<u32>,
}

/// `customer.addresses.update.after`: an address was updated.
#[derive(Event)]
pub struct CustomerAddressUpdated {
    pub address: CustomerAddress,
}

/// `customer.subscription.before`: an email is about to be subscribed to the newsletter.
#[derive(Event)]
pub struct CustomerSubscribing;

/// `customer.subscription.after`: an email was subscribed to the newsletter.
#[derive(Event)]
pub struct CustomerSubscribed {
    pub subscription: SubscribersList,
}

/// `customer.account.gdpr-request.create.before`: the customer is about to file a data request.
#[derive(Event)]
pub struct GdprRequestCreating;

/// `customer.account.gdpr-request.create.after`: the customer filed a data request; the shop's
/// listener flashes onto the request's session.
#[derive(Event)]
pub struct GdprRequestCreated {
    pub request: GDPRDataRequest,
    pub session: Session,
}

/// `customer.gdpr-request.create.after`: a data request was filed, for the admin's listener.
#[derive(Event)]
pub struct CustomerGdprRequestCreated {
    pub request: GDPRDataRequest,
}

/// `customer.account.gdpr-request.update.before`: the customer is about to revoke a data request.
#[derive(Event)]
pub struct GdprRequestUpdating;

/// `customer.account.gdpr-request.update.after`: the customer revoked a data request.
#[derive(Event)]
pub struct GdprRequestUpdated {
    pub request: GDPRDataRequest,
}

/// `customer.gdpr-request.update.after`: a data request changed, for the admin's listener.
#[derive(Event)]
pub struct CustomerGdprRequestUpdated {
    pub request: GDPRDataRequest,
}
