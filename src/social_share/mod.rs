//! Bagisto's `Webkul\SocialShare` package: the share links under a product's compare button.
//! Its views are `resources/views/social_share`; its settings are the admin's
//! `catalog.products.social_share` configuration group.

use std::sync::Once;

use crate::support::theme::{self, RenderTemplate};

/// Port of `Webkul\SocialShare\Providers\EventServiceProvider::boot`: the share links after the
/// product page's compare button.
pub fn boot() {
    static LISTENING: Once = Once::new();

    LISTENING.call_once(|| {
        theme::listen_render("bagisto.shop.products.view.compare.after", |_| {
            vec![RenderTemplate::View("social_share::share".to_owned())]
        });
    });
}
