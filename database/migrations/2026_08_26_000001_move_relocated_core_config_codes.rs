// Ported from packages/Webkul/Core/src/Database/Migrations/2026_08_26_000001_move_relocated_core_config_codes.php
use laravel::db::Transaction;

use crate::support::migrations::relocate_config;

const RELOCATED: [(&str, &str); 2] = [
    ("catalog.products.storefront.buy_now_button_display", "catalog.products.product_view_page.buy_now_button_display"),
    ("sales.checkout.my_cart.summary", "sales.checkout.mini_cart.summary"),
];

pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for (from, to) in RELOCATED {
        relocate_config(from, to).await?;
    }

    Ok(())
}
