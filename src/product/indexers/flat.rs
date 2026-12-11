//! Port of `Webkul\Product\Helpers\Indexers\Flat`: the `product_flat` rows.

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Values, col};
use laravel::stream::TryStreamExt;

use super::BATCH_SIZE;
use crate::models::category::Category;
use crate::models::core::Channel;
use crate::models::product::Product;
use crate::product::data::{Loader, ProductData, attribute_value_for, sql_value};
use crate::product::types;
use crate::support::core::grammar::group_concat;
use crate::support::core::{self, Core};
use crate::support::translator;

/// Port of `Webkul\Product\Helpers\Indexers\Flat`: the `product_flat` rows.
#[derive(Clone, Copy, Debug, Default)]
pub struct FlatIndexer;

impl FlatIndexer {
    /// Port of `Flat::refresh`: rewrites the product's flat rows on each of its channels and in
    /// each of their locales.
    pub async fn refresh(&self, product: &Product) -> laravel::Result<()> {
        let mut run = Run::new().await?;

        let product_ids = run.write_flat_rows(product).await?;

        self.refresh_derived_columns(&product_ids).await
    }

    /// Port of `Flat::refreshDerivedColumns`: recomputes the columns the flat rows derive from
    /// other tables (quantity, images count, base image, attribute family and category names).
    pub async fn refresh_derived_columns(&self, product_ids: &[u32]) -> laravel::Result<()> {
        if product_ids.is_empty() {
            return Ok(());
        }

        db::table("product_flat")
            .filter(col("product_id").is_in(product_ids))
            .update(derived_columns())
            .await?;

        Ok(())
    }

    /// Port of `Flat::refreshDerivedColumns(null)`: recomputes the derived columns of every flat
    /// row.
    pub async fn refresh_all_derived_columns(&self) -> laravel::Result<()> {
        db::table("product_flat").update(derived_columns()).await?;

        Ok(())
    }

    /// Port of `Flat::refreshAdminLocale`: rewrites only the admin locale flat rows of the products.
    pub async fn refresh_admin_locale(&self, products: &[Product]) -> laravel::Result<()> {
        let mut run = Run::new().await?;
        let mut product_ids = Vec::new();

        for product in products {
            for item in product_with_variants(product).await? {
                run.write_admin_locale_rows(&item).await?;

                product_ids.push(item.id);
            }
        }

        self.refresh_derived_columns(&product_ids).await
    }

    /// Port of `Flat::reindexFull`: rewrites the flat rows of every product, batch by batch.
    pub async fn reindex_full(&self) -> laravel::Result<()> {
        let mut run = Run::new().await?;
        let mut pages = Product::query().chunk_by_id(BATCH_SIZE as u64);

        while let Some(products) = pages.try_next().await? {
            let mut product_ids = Vec::new();

            for product in &products {
                product_ids.extend(run.write_flat_rows(product).await?);
            }

            self.refresh_derived_columns(&product_ids).await?;
        }

        Ok(())
    }
}

/// One indexing run: the channels, flat columns and family attributes it reads once.
struct Run {
    core: std::sync::Arc<Core>,
    flat_columns: Vec<String>,
    loader: Loader,
}

impl Run {
    async fn new() -> laravel::Result<Self> {
        Ok(Self {
            core: core::load().await?,
            flat_columns: flat_columns().await?,
            loader: Loader::new(),
        })
    }

    /// `Flat::writeFlatRows`: the flat rows of the product and its variants, returning their ids.
    async fn write_flat_rows(&mut self, product: &Product) -> laravel::Result<Vec<u32>> {
        let mut product_ids = Vec::new();

        for item in product_with_variants(product).await? {
            self.update_or_create(&item).await?;

            product_ids.push(item.id);
        }

        Ok(product_ids)
    }

    /// `Flat::updateOrCreate`: the rows on each of the product's channels, in each of their
    /// locales; on the product update page, the rows on the channels it left are deleted.
    async fn update_or_create(&mut self, product: &Product) -> laravel::Result<()> {
        let data = self.loader.load_flat(product).await?;
        let channel_ids = self.channel_ids(&data);
        let core = std::sync::Arc::clone(&self.core);

        for channel in core.all_channels() {
            if channel_ids.contains(&channel.id) {
                for locale_code in self.locale_codes(channel) {
                    self.write_flat_row(&data, channel, &locale_code).await?;
                }
            } else if core.request().route_name.as_deref() == Some("admin.catalog.products.update") {
                db::table("product_flat")
                    .filter(col("product_id").eq(product.id))
                    .filter(col("channel").eq(&channel.code))
                    .delete()
                    .await?;
            }
        }

        Ok(())
    }

    /// `Flat::writeAdminLocaleRows`: the admin locale row on each of the product's channels.
    async fn write_admin_locale_rows(&mut self, product: &Product) -> laravel::Result<()> {
        let data = self.loader.load_flat(product).await?;
        let channel_ids = self.channel_ids(&data);
        let core = std::sync::Arc::clone(&self.core);
        let locale = translator::locale();

        for channel in core
            .all_channels()
            .iter()
            .filter(|channel| channel_ids.contains(&channel.id))
        {
            self.write_flat_row(&data, channel, &locale).await?;
        }

        Ok(())
    }

    /// `Flat::writeFlatRow`: the product's row for one channel and locale, with its values read
    /// as the product model reads them on that channel.
    async fn write_flat_row(&self, data: &ProductData, channel: &Channel, locale_code: &str) -> laravel::Result<()> {
        let product = &data.product;
        let value_locale_code = self.core.resolve_locale_code(channel, locale_code);

        let mut values = Values::new()
            .set("type", &product.r#type)
            .set("sku", &product.sku)
            .set("attribute_family_id", product.attribute_family_id);

        for attribute in data.attributes.iter() {
            if !self.flat_columns.contains(&attribute.code) || attribute.code == "sku" {
                continue;
            }

            let value = attribute_value_for(
                &data.attribute_values,
                attribute,
                Some(&channel.code),
                Some(&value_locale_code),
                &self.core,
            );

            // The flat row's boolean columns take a boolean on PostgreSQL, whatever the value
            // column held.
            let value = match (attribute.r#type.as_str(), &value) {
                ("boolean", serde_json::Value::Number(number)) => serde_json::Value::Bool(number.as_f64() != Some(0.0)),
                ("boolean", serde_json::Value::String(text)) => {
                    serde_json::Value::Bool(!matches!(text.as_str(), "" | "0"))
                }
                _ => value,
            };

            values = values.set(&attribute.code, sql_value(&value));
        }

        let existing: Option<u32> = db::table("product_flat")
            .filter(col("product_id").eq(product.id))
            .filter(col("channel").eq(&channel.code))
            .filter(col("locale").eq(locale_code))
            .order_by("id")
            .value("id")
            .await?;

        let now = laravel::now().timestamp();

        match existing {
            Some(id) => {
                db::table("product_flat")
                    .filter(col("id").eq(id))
                    .update(values.set("updated_at", now))
                    .await?;
            }
            None => {
                db::table("product_flat")
                    .insert(
                        values
                            .set("product_id", product.id)
                            .set("channel", &channel.code)
                            .set("locale", locale_code)
                            .set("created_at", now)
                            .set("updated_at", now),
                    )
                    .await?;
            }
        }

        Ok(())
    }

    /// `Flat::getChannelIds`: the product's channels, the default channel when it has none.
    fn channel_ids(&self, data: &ProductData) -> Vec<u32> {
        if !data.channel_ids.is_empty() {
            return data.channel_ids.clone();
        }

        self.core
            .default_channel()
            .map(|channel| vec![channel.id])
            .unwrap_or_default()
    }

    /// `Flat::getLocaleCodes`: the channel's locales and the admin locale, once each.
    fn locale_codes(&self, channel: &Channel) -> Vec<String> {
        let mut codes: Vec<String> = self
            .core
            .channel_locales(channel)
            .into_iter()
            .map(|locale| locale.code.clone())
            .collect();

        codes.push(translator::locale());

        let mut unique = Vec::with_capacity(codes.len());
        for code in codes {
            if !unique.contains(&code) {
                unique.push(code);
            }
        }

        unique
    }
}

/// `Flat::getProductWithVariants`: the product followed by its variants, when its type has them.
async fn product_with_variants(product: &Product) -> laravel::Result<Vec<Product>> {
    let mut products = vec![product.clone()];

    if types::has_variants(&product.r#type) {
        products.extend(
            Product::query()
                .filter(Product::parent_id.eq(product.id))
                .order_by(Product::id)
                .get()
                .await?,
        );
    }

    Ok(products)
}

/// `Schema::getColumnListing('product_flat')`.
async fn flat_columns() -> laravel::Result<Vec<String>> {
    let columns = db::default_connection()?.schema().columns("product_flat").await?;

    Ok(columns.into_iter().map(|column| column.name).collect())
}

/// The values of the derived columns, each a subquery on the flat row's product.
fn derived_columns() -> Values {
    Values::new()
        .set(
            "quantity",
            db::raw!("(SELECT SUM(qty) FROM product_inventories WHERE product_id = product_flat.product_id)"),
        )
        .set(
            "images_count",
            db::raw!("(SELECT COUNT(*) FROM product_images WHERE product_id = product_flat.product_id)"),
        )
        .set(
            "base_image",
            db::raw!(
                "(SELECT path FROM product_images WHERE product_id = product_flat.product_id ORDER BY position, id LIMIT 1)"
            ),
        )
        .set(
            "attribute_family_name",
            db::raw!("(SELECT name FROM attribute_families WHERE id = product_flat.attribute_family_id)"),
        )
        .set("category_name", db::raw!(AssertSqlSafe(category_paths_expression())))
}

/// `Flat::categoryPathsExpression`: the categories a product sits in, each read as its chain of
/// ancestors below the root, placed by nested set bounds.
fn category_paths_expression() -> String {
    let name = group_concat("ct.name", Category::PATH_SEPARATOR, false, Some("ancestor._lft"));
    let path = format!(
        "(SELECT {name} \
         FROM categories ancestor \
         INNER JOIN category_translations ct ON ct.category_id = ancestor.id AND ct.locale = product_flat.locale \
         WHERE ancestor._lft <= category._lft AND ancestor._rgt >= category._rgt AND ancestor.parent_id IS NOT NULL)"
    );
    let paths = group_concat(&path, Category::PATH_DELIMITER, false, Some("category._lft"));

    format!(
        "(SELECT {paths} \
         FROM product_categories pc \
         INNER JOIN categories category ON category.id = pc.category_id \
         WHERE pc.product_id = product_flat.product_id)"
    )
}
