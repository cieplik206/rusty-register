//! Port of `packages/Webkul/Admin/src/Helpers/Reporting/Product.php`.

use std::ops::Deref;

use laravel::db::{self, Builder, col};
use laravel::time::ZonedDateTime;
use serde_json::{Map, Value, json};

use super::{Progress, Window, between, count, format_base_price, limited, number, product_images, rows, sum};
use crate::models::product::Product;

/// Port of `Webkul\Admin\Helpers\Reporting\Product`: product figures for a reporting window.
#[derive(Clone, Debug)]
pub struct ProductReporting {
    pub window: Window,
}

impl Deref for ProductReporting {
    type Target = Window;

    fn deref(&self) -> &Window {
        &self.window
    }
}

/// `$item->product?->price`: the price attribute of the product, when it still exists.
pub async fn product_price(product: Option<&Product>) -> laravel::Result<Value> {
    match product {
        Some(product) => product.attribute_value("price").await,
        None => Ok(Value::Null),
    }
}

impl ProductReporting {
    pub fn new(window: Window) -> Self {
        Self { window }
    }

    fn sold_items(&self) -> Builder {
        db::table("order_items")
            .left_join("orders", col("order_items.order_id").eq(col("orders.id")))
            .filter(self.in_channels("orders.channel_id"))
    }

    fn wishlist(&self) -> Builder {
        db::table("wishlist_items").filter(self.in_channels("channel_id"))
    }

    /// `getTotalSoldQuantitiesProgress()`.
    pub async fn total_sold_quantities_progress(&self) -> laravel::Result<Progress<i64>> {
        Ok(Progress::new(
            self.total_sold_quantities(&self.last_start_date, &self.last_end_date)
                .await?,
            self.total_sold_quantities(&self.start_date, &self.end_date).await?,
        ))
    }

    /// `getPreviousTotalSoldQuantitiesOverTime()`.
    pub async fn previous_total_sold_quantities_over_time(&self) -> laravel::Result<Vec<Value>> {
        self.total_sold_quantities_over_time(&self.last_start_date, &self.last_end_date, "auto")
            .await
    }

    /// `getCurrentTotalSoldQuantitiesOverTime($period)`.
    pub async fn current_total_sold_quantities_over_time(&self, period: &str) -> laravel::Result<Vec<Value>> {
        self.total_sold_quantities_over_time(&self.start_date, &self.end_date, period)
            .await
    }

    /// `getTotalSoldQuantities($startDate, $endDate)`, an `int` in PHP.
    pub async fn total_sold_quantities(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<i64> {
        Ok(sum(
            self.sold_items().filter(between("order_items.created_at", start, end)),
            "qty_invoiced - qty_refunded",
        )
        .await? as i64)
    }

    /// `getTotalProductsAddedToWishlistProgress()`.
    pub async fn total_products_added_to_wishlist_progress(&self) -> laravel::Result<Progress<i64>> {
        Ok(Progress::new(
            self.total_products_added_to_wishlist(&self.last_start_date, &self.last_end_date)
                .await?,
            self.total_products_added_to_wishlist(&self.start_date, &self.end_date)
                .await?,
        ))
    }

    /// `getPreviousTotalProductsAddedToWishlistOverTime()`.
    pub async fn previous_total_products_added_to_wishlist_over_time(&self) -> laravel::Result<Vec<Value>> {
        self.total_products_added_to_wishlist_over_time(&self.last_start_date, &self.last_end_date, "auto")
            .await
    }

    /// `getCurrentTotalProductsAddedToWishlistOverTime($period)`.
    pub async fn current_total_products_added_to_wishlist_over_time(
        &self,
        period: &str,
    ) -> laravel::Result<Vec<Value>> {
        self.total_products_added_to_wishlist_over_time(&self.start_date, &self.end_date, period)
            .await
    }

    /// `getTotalProductsAddedToWishlist($startDate, $endDate)`.
    pub async fn total_products_added_to_wishlist(
        &self,
        start: &ZonedDateTime,
        end: &ZonedDateTime,
    ) -> laravel::Result<i64> {
        count(self.wishlist().filter(between("created_at", start, end))).await
    }

    fn approved_reviews(&self) -> Builder {
        db::table("product_reviews")
            .left_join(
                "product_channels",
                col("product_reviews.product_id").eq(col("product_channels.product_id")),
            )
            .filter(col("status").eq("approved"))
            .filter(self.in_channels("channel_id"))
    }

    /// `getTotalReviewsProgress()`.
    pub async fn total_reviews_progress(&self) -> laravel::Result<Progress<i64>> {
        Ok(Progress::new(
            self.total_reviews(&self.last_start_date, &self.last_end_date).await?,
            self.total_reviews(&self.start_date, &self.end_date).await?,
        ))
    }

    /// `getTotalReviews($startDate, $endDate)`.
    pub async fn total_reviews(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<i64> {
        count(self.approved_reviews().filter(between("created_at", start, end))).await
    }

    /// `getStockThresholdProducts($limit)`: the inventories of the channels' products, lowest
    /// stock first.
    pub async fn stock_threshold_products(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = db::table("product_inventories")
            .left_join(
                "product_channels",
                col("product_inventories.product_id").eq(col("product_channels.product_id")),
            )
            .select([
                db::raw!("MIN(product_inventories.id)").alias("id"),
                col("product_inventories.product_id").alias("product_id"),
                col("product_inventories.inventory_source_id").alias("inventory_source_id"),
                db::raw!("SUM(qty)").alias("total_qty"),
            ])
            .filter(self.in_channels("channel_id"))
            .group_by([
                "product_inventories.product_id",
                "product_inventories.inventory_source_id",
            ])
            .order_by(col("total_qty").asc());

        rows(limited(query, limit)).await
    }

    /// The window's top level order items grouped by product, with the aggregate `value` under
    /// `alias`, keeping those whose aggregate is positive.
    async fn top_selling(
        &self,
        value: &str,
        alias: &str,
        limit: Option<u64>,
    ) -> laravel::Result<Vec<Map<String, Value>>> {
        use laravel::db::AssertSqlSafe;

        let query = self
            .sold_items()
            .select([
                db::raw!("MIN(order_items.id)").alias("id"),
                col("order_items.product_id").alias("product_id"),
                col("order_items.product_type").alias("product_type"),
                col("order_items.name").alias("name"),
                col("order_items.price").alias("price"),
                db::raw!(AssertSqlSafe(value.to_owned())).alias(alias),
            ])
            .filter(col("parent_id").is_null())
            .filter(between("order_items.created_at", &self.start_date, &self.end_date))
            .having(db::raw!(AssertSqlSafe(format!("{value} > 0"))))
            .group_by([
                "order_items.product_id",
                "order_items.product_type",
                "order_items.name",
                "order_items.price",
            ])
            .order_by(col(alias).desc());

        rows(limited(query, limit)).await
    }

    /// `['id' => .., 'name' => .., 'price' => .., 'formatted_price' => .., 'images' => ..]` of a
    /// top selling item.
    async fn top_selling_item(item: &Map<String, Value>) -> laravel::Result<Map<String, Value>> {
        let product_id = item
            .get("product_id")
            .and_then(Value::as_u64)
            .and_then(|id| u32::try_from(id).ok());

        let product = match product_id {
            Some(id) => Product::find(id).await?,
            None => None,
        };

        let images = match &product {
            Some(product) => json!(product_images(product.id).await?),
            None => Value::Null,
        };

        let mut row = Map::new();
        row.insert("id".to_owned(), item.get("product_id").cloned().unwrap_or(Value::Null));
        row.insert("name".to_owned(), item.get("name").cloned().unwrap_or(Value::Null));
        row.insert("price".to_owned(), product_price(product.as_ref()).await?);
        row.insert(
            "formatted_price".to_owned(),
            json!(format_base_price(number(item.get("price").unwrap_or(&Value::Null)))),
        );
        row.insert("images".to_owned(), images);

        Ok(row)
    }

    /// `getTopSellingProductsByRevenue($limit)`.
    pub async fn top_selling_products_by_revenue(
        &self,
        limit: Option<u64>,
    ) -> laravel::Result<Vec<Map<String, Value>>> {
        let items = self
            .top_selling("SUM(base_total_invoiced - base_amount_refunded)", "revenue", limit)
            .await?;

        let mut products = Vec::new();
        for item in items {
            let revenue = item.get("revenue").cloned().unwrap_or(Value::Null);

            let mut product = Self::top_selling_item(&item).await?;
            let images = product.remove("images").unwrap_or(Value::Null);
            product.insert("revenue".to_owned(), revenue.clone());
            product.insert(
                "formatted_revenue".to_owned(),
                json!(format_base_price(number(&revenue))),
            );
            product.insert("images".to_owned(), images);

            products.push(product);
        }

        Ok(products)
    }

    /// `getTopSellingProductsByQuantity($limit)`.
    pub async fn top_selling_products_by_quantity(
        &self,
        limit: Option<u64>,
    ) -> laravel::Result<Vec<Map<String, Value>>> {
        let items = self
            .top_selling("SUM(qty_invoiced - qty_refunded)", "total_qty_ordered", limit)
            .await?;

        let mut products = Vec::new();
        for item in items {
            let mut product = Self::top_selling_item(&item).await?;
            let images = product.remove("images").unwrap_or(Value::Null);
            product.insert(
                "total_qty_ordered".to_owned(),
                item.get("total_qty_ordered").cloned().unwrap_or(Value::Null),
            );
            product.insert("images".to_owned(), images);

            products.push(product);
        }

        Ok(products)
    }

    /// `getProductsWithMostReviews($limit)`, each with its product's `product_name`.
    pub async fn products_with_most_reviews(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = self
            .approved_reviews()
            .select([
                db::raw!("MIN(product_reviews.id)").alias("id"),
                col("product_reviews.product_id").alias("product_id"),
                db::raw!("COUNT(*)").alias("reviews"),
            ])
            .filter(between("created_at", &self.start_date, &self.end_date))
            .group_by(["product_reviews.product_id"])
            .order_by(col("reviews").desc());

        let mut reviews = rows(limited(query, limit)).await?;
        for review in &mut reviews {
            let product_id = review
                .get("product_id")
                .and_then(Value::as_u64)
                .and_then(|id| u32::try_from(id).ok());

            let name = match product_id {
                Some(id) => match Product::find(id).await? {
                    Some(product) => product.attribute_value("name").await?,
                    None => Value::Null,
                },
                None => Value::Null,
            };

            review.insert("product_name".to_owned(), name);
        }

        Ok(reviews)
    }

    /// `getLastSearchTerms($limit)`.
    pub async fn last_search_terms(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = db::table("search_terms")
            .filter(self.in_channels("channel_id"))
            .filter(between("updated_at", &self.start_date, &self.end_date))
            .order_by(col("updated_at").desc());

        rows(limited(query, limit)).await
    }

    /// `getTopSearchTerms($limit)`.
    pub async fn top_search_terms(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = db::table("search_terms")
            .filter(self.in_channels("channel_id"))
            .order_by(col("uses").desc());

        rows(limited(query, limit)).await
    }

    /// `getTotalSoldQuantitiesOverTime($startDate, $endDate, $period)`.
    pub async fn total_sold_quantities_over_time(
        &self,
        start: &ZonedDateTime,
        end: &ZonedDateTime,
        period: &str,
    ) -> laravel::Result<Vec<Value>> {
        self.window
            .over_time(
                self.sold_items(),
                "order_items.created_at",
                start,
                end,
                "COUNT(*)",
                period,
                false,
            )
            .await
    }

    /// `getTotalProductsAddedToWishlistOverTime($startDate, $endDate, $period)`.
    pub async fn total_products_added_to_wishlist_over_time(
        &self,
        start: &ZonedDateTime,
        end: &ZonedDateTime,
        period: &str,
    ) -> laravel::Result<Vec<Value>> {
        self.window
            .over_time(self.wishlist(), "created_at", start, end, "COUNT(*)", period, false)
            .await
    }
}
