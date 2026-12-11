//! Port of `packages/Webkul/FPC/src/Listeners/*.php` and their `EventServiceProvider`: what the
//! page cache forgets when the storefront's content changes.
//!
//! Each Bagisto listener method is a function of its module here, taking what the event carries;
//! [`subscribers`] holds the `#[listener]`s that hand each event to it. The `*.before` listeners
//! run at dispatch, as PHP runs them, so they still find the row about to be deleted.

use std::any::type_name_of_val;

/// Port of `Webkul\FPC\Providers\EventServiceProvider::$listen`, as `Event::getRawListeners()`
/// reads it: the paths of the listener functions the page cache subscribes to the event of that
/// Bagisto name (`catalog.product.create.after`, ...).
pub fn subscriptions(event: &str) -> Vec<String> {
    let listeners: Vec<&str> = match event {
        "catalog.product.create.after" => vec![type_name_of_val(&product::after_create)],
        "catalog.product.update.after" => vec![type_name_of_val(&product::after_update)],
        "catalog.product.delete.before" => vec![type_name_of_val(&product::before_delete)],
        "catalog.category.create.after" => vec![type_name_of_val(&category::after_create)],
        "catalog.category.update.after" => vec![type_name_of_val(&category::after_update)],
        "catalog.category.delete.before" => vec![type_name_of_val(&category::before_delete)],
        "catalog.product.price.reindex.after" | "promotions.catalog_rule.reindex.after" => {
            vec![type_name_of_val(&price::after_reindex)]
        }
        "customer.review.update.after" => vec![type_name_of_val(&review::after_update)],
        "customer.review.delete.before" => vec![type_name_of_val(&review::before_delete)],
        "checkout.order.save.after" | "sales.order.cancel.after" => {
            vec![type_name_of_val(&order::after_cancel_or_create)]
        }
        "sales.refund.save.after" => vec![type_name_of_val(&refund::after_create)],
        "cms.page.update.after" => vec![type_name_of_val(&page::after_update)],
        "cms.page.delete.before" => vec![type_name_of_val(&page::before_delete)],
        "section.create.after" => vec![type_name_of_val(&section::after_create)],
        "section.update.after" => vec![type_name_of_val(&section::after_update)],
        "section.delete.before" => vec![type_name_of_val(&section::before_delete)],
        "core.channel.update.after" => vec![type_name_of_val(&channel::after_update)],
        "core.configuration.save.after" => vec![type_name_of_val(&core_config::after_update)],
        "marketing.search_seo.url_rewrites.update.after" => vec![type_name_of_val(&url_rewrite::after_update)],
        "marketing.search_seo.url_rewrites.delete.before" => {
            vec![type_name_of_val(&url_rewrite::before_delete)]
        }
        _ => Vec::new(),
    };

    listeners.into_iter().map(str::to_owned).collect()
}

/// Port of `Webkul\FPC\Listeners\Category`.
pub mod category {
    use crate::fpc::forgets_pages::{forget_paths, home_path};
    use crate::models::category::{Category, CategoryTranslation};
    use crate::support::core;

    /// Port of `Webkul\FPC\Listeners\Category::afterCreate`: drops the home page.
    pub async fn after_create(category: &Category) -> laravel::Result<()> {
        let _ = category;

        forget_paths(&[home_path()]).await
    }

    /// Port of `Webkul\FPC\Listeners\Category::afterUpdate`: drops the category's pages in every
    /// locale and the home page.
    pub async fn after_update(category: &Category) -> laravel::Result<()> {
        forget_paths(&forgettable_paths(category).await?).await
    }

    /// Port of `Webkul\FPC\Listeners\Category::beforeDelete`: drops the pages of the category
    /// about to be deleted, if it still exists.
    pub async fn before_delete(category_id: u32) -> laravel::Result<()> {
        let Some(category) = Category::find(category_id).await? else {
            return Ok(());
        };

        forget_paths(&forgettable_paths(&category).await?).await
    }

    /// Port of `Category::forgettablePaths`: the category's own page in every locale, and the home
    /// page it is listed on.
    async fn forgettable_paths(category: &Category) -> laravel::Result<Vec<String>> {
        let mut paths = vec![home_path()];

        paths.extend(slug_paths(category).await?);

        Ok(paths)
    }

    /// `'/'.$category->translate($locale->code)->slug` for each of `core()->getAllLocales()` the
    /// category has a translation in.
    pub(crate) async fn slug_paths(category: &Category) -> laravel::Result<Vec<String>> {
        let core = core::load().await?;
        let translations = CategoryTranslation::query()
            .filter(CategoryTranslation::category_id.eq(category.id))
            .order_by(CategoryTranslation::id)
            .get()
            .await?;

        Ok(core
            .all_locales()
            .into_iter()
            .filter_map(|locale| {
                translations
                    .iter()
                    .find(|translation| translation.locale == locale.code)
                    .map(|translation| format!("/{}", translation.slug))
            })
            .collect())
    }
}

/// Port of `Webkul\FPC\Listeners\Product`.
pub mod product {
    use crate::fpc::forgets_pages::{forget_paths, home_path};
    use crate::models::product::{Product, ProductBundleOption, ProductBundleOptionProduct, ProductGroupedProduct};

    /// Port of `Webkul\FPC\Listeners\Product::afterCreate`.
    pub async fn after_create(product: &Product) -> laravel::Result<()> {
        forget_paths(&forgettable_urls(product).await?).await
    }

    /// Port of `Webkul\FPC\Listeners\Product::afterUpdate`.
    pub async fn after_update(product: &Product) -> laravel::Result<()> {
        forget_paths(&forgettable_urls(product).await?).await
    }

    /// Port of `Webkul\FPC\Listeners\Product::beforeDelete`: drops the pages of the product about
    /// to be deleted, if it still exists.
    pub async fn before_delete(product_id: u32) -> laravel::Result<()> {
        let Some(product) = Product::find(product_id).await? else {
            return Ok(());
        };

        forget_paths(&forgettable_urls(&product).await?).await
    }

    /// Port of `Webkul\FPC\Listeners\Product::getForgettableUrls`: the home page, and the page and
    /// category listings of the product and of the products it is part of.
    pub async fn forgettable_urls(product: &Product) -> laravel::Result<Vec<String>> {
        let mut urls = vec![home_path()];

        for related in all_related_products(product).await? {
            if let Some(url_key) = related
                .attribute_value("url_key")
                .await?
                .as_str()
                .filter(|url_key| !url_key.is_empty() && *url_key != "0")
            {
                urls.push(format!("/{url_key}"));
            }

            urls.extend(category_urls(&related).await?);
        }

        Ok(urls)
    }

    /// Port of `Product::getCategoryUrls`: the listing pages a product is shown on, in every
    /// locale.
    async fn category_urls(product: &Product) -> laravel::Result<Vec<String>> {
        let mut urls = Vec::new();

        for category in product.categories().get().await? {
            urls.extend(super::category::slug_paths(&category).await?);
        }

        Ok(urls)
    }

    /// Port of `Product::getAllRelatedProducts`: a simple product with its configurable, bundles
    /// and groups, or a configurable's fresh variants before it.
    pub async fn all_related_products(product: &Product) -> laravel::Result<Vec<Product>> {
        let mut products = vec![product.clone()];

        match product.r#type.as_str() {
            "simple" => {
                if let Some(parent_id) = product.parent_id.filter(|parent_id| *parent_id != 0)
                    && let Some(parent) = Product::find(parent_id).await?
                {
                    products.push(parent);
                }

                products.extend(parent_bundle_products(product).await?);
                products.extend(parent_group_products(product).await?);
            }
            "configurable" => {
                products = Product::query()
                    .filter(Product::parent_id.eq(product.id))
                    .order_by(Product::id)
                    .get()
                    .await?;

                products.push(product.clone());
            }
            _ => {}
        }

        Ok(products)
    }

    /// Port of `Product::getParentBundleProducts`: the bundle of each bundle option the product is
    /// offered in.
    async fn parent_bundle_products(product: &Product) -> laravel::Result<Vec<Product>> {
        let option_products = ProductBundleOptionProduct::query()
            .filter(ProductBundleOptionProduct::product_id.eq(product.id))
            .order_by(ProductBundleOptionProduct::id)
            .get()
            .await?;

        let mut products = Vec::new();

        for option_product in option_products {
            if let Some(option) = ProductBundleOption::find(option_product.product_bundle_option_id).await?
                && let Some(bundle) = Product::find(option.product_id).await?
            {
                products.push(bundle);
            }
        }

        Ok(products)
    }

    /// Port of `Product::getParentGroupProducts`: the grouped products the product is part of.
    async fn parent_group_products(product: &Product) -> laravel::Result<Vec<Product>> {
        let grouped_products = ProductGroupedProduct::query()
            .filter(ProductGroupedProduct::associated_product_id.eq(product.id))
            .order_by(ProductGroupedProduct::id)
            .get()
            .await?;

        let mut products = Vec::new();

        for grouped in grouped_products {
            if let Some(group) = Product::find(grouped.product_id).await? {
                products.push(group);
            }
        }

        Ok(products)
    }
}

/// Port of `Webkul\FPC\Listeners\Price`.
pub mod price {
    use crate::fpc::forgets_pages::forget_paths;
    use crate::fpc::response_cache;
    use crate::models::product::Product;

    /// `Webkul\FPC\Listeners\Price::PER_PRODUCT_FORGET_LIMIT`: past this many products, the whole
    /// page cache is cleared instead of walking them one by one.
    pub const PER_PRODUCT_FORGET_LIMIT: u32 = 100;

    /// Port of `Webkul\FPC\Listeners\Price::afterReindex`: drops the pages of the reindexed
    /// products, or clears the page cache after a full or too wide reindex.
    pub async fn after_reindex(product_ids: Option<&[u32]>) -> laravel::Result<()> {
        if !response_cache::enabled() {
            return Ok(());
        }

        let Some(product_ids) = product_ids.filter(|ids| ids.len() <= PER_PRODUCT_FORGET_LIMIT as usize) else {
            return crate::fpc::clear().await;
        };

        let products = Product::query()
            .filter(Product::id.is_in(product_ids.to_vec()))
            .get()
            .await?;

        let mut urls = Vec::new();

        for product in &products {
            urls.extend(super::product::forgettable_urls(product).await?);
        }

        forget_paths(&urls).await
    }
}

/// Port of `Webkul\FPC\Listeners\Review`.
pub mod review {
    use crate::fpc::forgets_pages::forget_pages;
    use crate::models::product::{Product, ProductReview};

    /// Port of `Webkul\FPC\Listeners\Review::afterUpdate`: drops the reviewed product's page.
    pub async fn after_update(review: &ProductReview) -> laravel::Result<()> {
        let path = product_path(review).await?;

        forget_pages(&[path.as_deref()]).await
    }

    /// Port of `Webkul\FPC\Listeners\Review::beforeDelete`.
    pub async fn before_delete(review_id: u32) -> laravel::Result<()> {
        let Some(review) = ProductReview::find(review_id).await? else {
            return Ok(());
        };

        let path = product_path(&review).await?;

        forget_pages(&[path.as_deref()]).await
    }

    /// Port of `Review::productPath`: the address of the product page the review is shown on.
    async fn product_path(review: &ProductReview) -> laravel::Result<Option<String>> {
        let Some(product) = Product::find(review.product_id).await? else {
            return Ok(None);
        };

        Ok(product
            .attribute_value("url_key")
            .await?
            .as_str()
            .filter(|url_key| !url_key.is_empty() && *url_key != "0")
            .map(|url_key| format!("/{url_key}")))
    }
}

/// Port of `Webkul\FPC\Listeners\Order`.
pub mod order {
    use crate::fpc::forgets_pages::forget_paths;
    use crate::models::product::Product;
    use crate::models::sales::{Order, OrderItem};

    /// Port of `Webkul\FPC\Listeners\Order::afterCancelOrCreate`: drops the pages of the ordered
    /// products, whose stock changed.
    pub async fn after_cancel_or_create(order: &Order) -> laravel::Result<()> {
        let items = OrderItem::query()
            .filter(OrderItem::order_id.eq(order.id))
            .order_by(OrderItem::id)
            .get()
            .await?;

        let mut urls = Vec::new();

        for item in items {
            let Some(product_id) = item.product_id else {
                continue;
            };
            let Some(product) = Product::find(product_id).await? else {
                continue;
            };

            urls.extend(super::product::forgettable_urls(&product).await?);
        }

        forget_paths(&urls).await
    }
}

/// Port of `Webkul\FPC\Listeners\Refund`.
pub mod refund {
    use crate::fpc::forgets_pages::forget_paths;
    use crate::models::product::Product;
    use crate::models::sales::{Refund, RefundItem};

    /// Port of `Webkul\FPC\Listeners\Refund::afterCreate`: drops the pages of the refunded
    /// products, whose stock changed.
    pub async fn after_create(refund: &Refund) -> laravel::Result<()> {
        let items = RefundItem::query()
            .filter(RefundItem::refund_id.eq(refund.id))
            .order_by(RefundItem::id)
            .get()
            .await?;

        let mut urls = Vec::new();

        for item in items {
            let Some(product_id) = item.product_id else {
                continue;
            };
            let Some(product) = Product::find(product_id).await? else {
                continue;
            };

            urls.extend(super::product::forgettable_urls(&product).await?);
        }

        forget_paths(&urls).await
    }
}

/// Port of `Webkul\FPC\Listeners\Page`.
pub mod page {
    use crate::fpc::forgets_pages::forget_paths;
    use crate::models::cms::{Page, PageTranslation};

    /// Port of `Webkul\FPC\Listeners\Page::afterUpdate`: drops the page under each of its
    /// translations' url keys.
    pub async fn after_update(page: &Page) -> laravel::Result<()> {
        forget_paths(&forgettable_paths(page.id).await?).await
    }

    /// Port of `Webkul\FPC\Listeners\Page::beforeDelete`.
    pub async fn before_delete(page_id: u32) -> laravel::Result<()> {
        let Some(page) = Page::find(page_id).await? else {
            return Ok(());
        };

        forget_paths(&forgettable_paths(page.id).await?).await
    }

    /// Port of `Page::forgettablePaths`: the page's address in every locale, since each
    /// translation carries its own url key.
    async fn forgettable_paths(page_id: u32) -> laravel::Result<Vec<String>> {
        Ok(PageTranslation::query()
            .filter(PageTranslation::cms_page_id.eq(page_id))
            .order_by(PageTranslation::id)
            .get()
            .await?
            .into_iter()
            .filter(|translation| !translation.url_key.is_empty() && translation.url_key != "0")
            .map(|translation| format!("/page/{}", translation.url_key))
            .collect())
    }
}

/// Port of `Webkul\FPC\Listeners\Section`.
pub mod section {
    use crate::fpc::forgets_pages::{forget_paths, home_path};
    use crate::models::theme::Section;

    /// Port of `Webkul\FPC\Listeners\Section::afterCreate`.
    pub async fn after_create(section: &Section) -> laravel::Result<()> {
        forget(Some(section)).await
    }

    /// Port of `Webkul\FPC\Listeners\Section::afterUpdate`: clears every page for a section the
    /// layout draws, else drops the home page.
    pub async fn after_update(section: &Section) -> laravel::Result<()> {
        forget(Some(section)).await
    }

    /// Port of `Webkul\FPC\Listeners\Section::beforeDelete`.
    pub async fn before_delete(section_id: u32) -> laravel::Result<()> {
        let section = Section::find(section_id).await?;

        forget(section.as_ref()).await
    }

    /// Port of `Section::forget`: every page for a type the layout draws, else the home page.
    async fn forget(section: Option<&Section>) -> laravel::Result<()> {
        let renders_in_layout = section
            .and_then(Section::type_instance)
            .is_some_and(|r#type| r#type.renders_in_layout());

        if renders_in_layout {
            return crate::fpc::clear().await;
        }

        forget_paths(&[home_path()]).await
    }
}

/// Port of `Webkul\FPC\Listeners\URLRewrite`.
pub mod url_rewrite {
    use crate::fpc::forgets_pages::forget_paths;
    use crate::models::marketing::URLRewrite;

    /// Port of `Webkul\FPC\Listeners\URLRewrite::afterUpdate`: drops the rewritten path.
    pub async fn after_update(url_rewrite: &URLRewrite) -> laravel::Result<()> {
        forget_paths(&[format!("/{}", url_rewrite.request_path)]).await
    }

    /// Port of `Webkul\FPC\Listeners\URLRewrite::beforeDelete`.
    pub async fn before_delete(url_rewrite_id: u32) -> laravel::Result<()> {
        let Some(url_rewrite) = URLRewrite::find(url_rewrite_id).await? else {
            return Ok(());
        };

        forget_paths(&[format!("/{}", url_rewrite.request_path)]).await
    }
}

/// Port of `Webkul\FPC\Listeners\Channel`.
pub mod channel {
    use crate::models::core::Channel;

    /// Port of `Webkul\FPC\Listeners\Channel::afterUpdate`: clears every page.
    pub async fn after_update(channel: &Channel) -> laravel::Result<()> {
        let _ = channel;

        crate::fpc::clear().await
    }
}

/// Port of `Webkul\FPC\Listeners\CoreConfig`.
pub mod core_config {
    /// Port of `Webkul\FPC\Listeners\CoreConfig::afterUpdate`: clears every page.
    pub async fn after_update() -> laravel::Result<()> {
        crate::fpc::clear().await
    }
}

/// The page cache's subscriptions: each Bagisto event handed to its listener above.
pub mod subscribers {
    use laravel::event::{Event, listener};

    use super::{category, channel, core_config, order, page, price, product, refund, review, section, url_rewrite};
    use crate::catalog_rule::events::CatalogRulePricesReindexed;
    use crate::cms::events::{PageDeleting, PageUpdated};
    use crate::events::{
        CategoryCreated, CategoryDeleting, CategoryUpdated, ChannelUpdated, ConfigurationSaved, OrderCanceled,
        OrderSaved, ProductCreated, ProductDeleting, ProductUpdated, RefundSaved, ReviewDeleting, ReviewUpdated,
        SectionCreated, SectionDeleting, SectionUpdated,
    };
    use crate::marketing::events::{URLRewriteDeleting, URLRewriteUpdated};
    use crate::product::events::ProductPricesReindexed;

    /// `catalog.product.create.after` → `Product::afterCreate`.
    #[listener]
    pub async fn forget_pages_on_product_created(event: Event<ProductCreated>) -> laravel::Result<()> {
        product::after_create(&event.product).await
    }

    /// `catalog.product.update.after` → `Product::afterUpdate`.
    #[listener]
    pub async fn forget_pages_on_product_updated(event: Event<ProductUpdated>) -> laravel::Result<()> {
        product::after_update(&event.product).await
    }

    /// `catalog.product.delete.before` → `Product::beforeDelete`.
    #[listener(at_dispatch)]
    pub async fn forget_pages_on_product_deleting(event: Event<ProductDeleting>) -> laravel::Result<()> {
        product::before_delete(event.product_id).await
    }

    /// `catalog.category.create.after` → `Category::afterCreate`.
    #[listener]
    pub async fn forget_pages_on_category_created(event: Event<CategoryCreated>) -> laravel::Result<()> {
        category::after_create(&event.category).await
    }

    /// `catalog.category.update.after` → `Category::afterUpdate`.
    #[listener]
    pub async fn forget_pages_on_category_updated(event: Event<CategoryUpdated>) -> laravel::Result<()> {
        category::after_update(&event.category).await
    }

    /// `catalog.category.delete.before` → `Category::beforeDelete`.
    #[listener(at_dispatch)]
    pub async fn forget_pages_on_category_deleting(event: Event<CategoryDeleting>) -> laravel::Result<()> {
        category::before_delete(event.category_id).await
    }

    /// `catalog.product.price.reindex.after` → `Price::afterReindex`.
    #[listener]
    pub async fn forget_pages_on_product_prices_reindexed(event: Event<ProductPricesReindexed>) -> laravel::Result<()> {
        price::after_reindex(event.product_ids.as_deref()).await
    }

    /// `promotions.catalog_rule.reindex.after` → `Price::afterReindex`.
    #[listener]
    pub async fn forget_pages_on_catalog_rule_prices_reindexed(
        event: Event<CatalogRulePricesReindexed>,
    ) -> laravel::Result<()> {
        price::after_reindex(event.product_ids.as_deref()).await
    }

    /// `customer.review.update.after` → `Review::afterUpdate`.
    #[listener]
    pub async fn forget_pages_on_review_updated(event: Event<ReviewUpdated>) -> laravel::Result<()> {
        review::after_update(&event.review).await
    }

    /// `customer.review.delete.before` → `Review::beforeDelete`.
    #[listener(at_dispatch)]
    pub async fn forget_pages_on_review_deleting(event: Event<ReviewDeleting>) -> laravel::Result<()> {
        review::before_delete(event.review_id).await
    }

    /// `checkout.order.save.after` → `Order::afterCancelOrCreate`.
    #[listener]
    pub async fn forget_pages_on_order_saved(event: Event<OrderSaved>) -> laravel::Result<()> {
        order::after_cancel_or_create(&event.order).await
    }

    /// `sales.order.cancel.after` → `Order::afterCancelOrCreate`.
    #[listener]
    pub async fn forget_pages_on_order_canceled(event: Event<OrderCanceled>) -> laravel::Result<()> {
        order::after_cancel_or_create(&event.order).await
    }

    /// `sales.refund.save.after` → `Refund::afterCreate`.
    #[listener]
    pub async fn forget_pages_on_refund_saved(event: Event<RefundSaved>) -> laravel::Result<()> {
        refund::after_create(&event.refund).await
    }

    /// `cms.page.update.after` → `Page::afterUpdate`.
    #[listener]
    pub async fn forget_pages_on_page_updated(event: Event<PageUpdated>) -> laravel::Result<()> {
        page::after_update(&event.page).await
    }

    /// `cms.page.delete.before` → `Page::beforeDelete`.
    #[listener(at_dispatch)]
    pub async fn forget_pages_on_page_deleting(event: Event<PageDeleting>) -> laravel::Result<()> {
        page::before_delete(event.page_id).await
    }

    /// `section.create.after` → `Section::afterCreate`.
    #[listener]
    pub async fn forget_pages_on_section_created(event: Event<SectionCreated>) -> laravel::Result<()> {
        section::after_create(&event.section).await
    }

    /// `section.update.after` → `Section::afterUpdate`.
    #[listener]
    pub async fn forget_pages_on_section_updated(event: Event<SectionUpdated>) -> laravel::Result<()> {
        section::after_update(&event.section).await
    }

    /// `section.delete.before` → `Section::beforeDelete`.
    #[listener(at_dispatch)]
    pub async fn forget_pages_on_section_deleting(event: Event<SectionDeleting>) -> laravel::Result<()> {
        section::before_delete(event.id).await
    }

    /// `core.channel.update.after` → `Channel::afterUpdate`.
    #[listener]
    pub async fn forget_pages_on_channel_updated(event: Event<ChannelUpdated>) -> laravel::Result<()> {
        channel::after_update(&event.channel).await
    }

    /// `core.configuration.save.after` → `CoreConfig::afterUpdate`.
    #[listener]
    pub async fn forget_pages_on_configuration_saved(_: Event<ConfigurationSaved>) -> laravel::Result<()> {
        core_config::after_update().await
    }

    /// `marketing.search_seo.url_rewrites.update.after` → `URLRewrite::afterUpdate`.
    #[listener]
    pub async fn forget_pages_on_url_rewrite_updated(event: Event<URLRewriteUpdated>) -> laravel::Result<()> {
        url_rewrite::after_update(&event.url_rewrite).await
    }

    /// `marketing.search_seo.url_rewrites.delete.before` → `URLRewrite::beforeDelete`.
    #[listener(at_dispatch)]
    pub async fn forget_pages_on_url_rewrite_deleting(event: Event<URLRewriteDeleting>) -> laravel::Result<()> {
        url_rewrite::before_delete(event.url_rewrite_id).await
    }
}
