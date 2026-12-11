//! Port of `ProductRepository::copy` and the `copy`, `copyAttributeValues` and
//! `copyRelationships` of `packages/Webkul/Product/src/Type/AbstractType.php` and its types.

use laravel::db::{self, Expr, IntoExpr, Values, col};
use laravel::storage;
use md5::{Digest, Md5};
use serde_json::Value;

use super::configurable::super_attributes_of;
use super::data::sql_value;
use crate::models::attribute::Attribute;
use crate::models::product::Product;
use crate::support::core::config::display;
use crate::support::translator::trans;

/// Port of `ProductRepository::copy`: a variant cannot be copied on its own.
pub async fn copy(id: u32) -> laravel::Result<Product> {
    let product = Product::find_or_fail(id).await?;

    if product.parent_id.is_some() {
        return Err(laravel::Error::msg(trans(
            "product::app.datagrid.variant-already-exist-message",
            &[],
        )));
    }

    db::transaction(async |_| copy_product(&product).await).await
}

/// Port of `AbstractType::copy`: the product under a temporary sku, with its attribute values and
/// relationships.
async fn copy_product(product: &Product) -> laravel::Result<Product> {
    let microtime = format!("{:?}", std::time::SystemTime::now());
    let sku = format!("temporary-sku-{}", &hex::encode(Md5::digest(microtime.as_bytes()))[..6]);

    let (columns, selections) = replicated_columns("products", &[("sku", sku.clone().into_expr())]).await?;

    db::table("products")
        .insert_using(
            columns,
            db::table("products")
                .select(selections)
                .filter(col("id").eq(product.id)),
        )
        .await?;

    let copied = Product::query()
        .filter(Product::sku.eq(sku))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("The product was not copied."))?;

    copy_attribute_values(product, &copied).await?;
    copy_relationships(product, &copied).await?;

    Ok(copied)
}

/// Port of `AbstractType::copyAttributeValues`: every value, the name, url key, sku and product
/// number marked as a copy and the status off.
async fn copy_attribute_values(product: &Product, copied: &Product) -> laravel::Result<()> {
    let name = display(&product.attribute_value("name").await?);
    let url_key = display(&product.attribute_value("url_key").await?);
    let product_number = display(&product.attribute_value("product_number").await?);

    let copy_value = |code: &str| -> Option<Value> {
        match code {
            "name" => Some(Value::String(trans(
                "product::app.datagrid.copy-of",
                &[("value", &name)],
            ))),
            "url_key" => Some(Value::String(trans(
                "product::app.datagrid.copy-of-slug",
                &[("value", &url_key)],
            ))),
            "sku" => Some(Value::String(copied.sku.clone())),
            "product_number" if !product_number.is_empty() => Some(Value::String(trans(
                "product::app.datagrid.copy-of-slug",
                &[("value", &product_number)],
            ))),
            "status" => Some(Value::from(0)),
            _ => None,
        }
    };

    let values: Vec<(u64, u32, Option<String>, Option<String>)> = db::table("product_attribute_values")
        .filter(col("product_id").eq(product.id))
        .select(["id", "attribute_id", "channel", "locale"])
        .order_by("id")
        .get()
        .await?;

    for (id, attribute_id, channel, locale) in values {
        let Some(attribute) = Attribute::find(attribute_id).await? else {
            continue;
        };

        let unique_id = [
            channel.unwrap_or_default(),
            locale.unwrap_or_default(),
            copied.id.to_string(),
            attribute.id.to_string(),
        ]
        .into_iter()
        .filter(|part| !part.is_empty() && part != "0")
        .collect::<Vec<_>>()
        .join("|");

        let mut overrides = vec![
            ("product_id", copied.id.into_expr()),
            ("unique_id", unique_id.into_expr()),
        ];

        if let Some(value) = copy_value(&attribute.code) {
            overrides.push((attribute.column_name(), sql_value(&value)));
        }

        replicate("product_attribute_values", id, &overrides).await?;
    }

    Ok(())
}

/// Port of `AbstractType::copyRelationships` and its type overrides.
async fn copy_relationships(product: &Product, copied: &Product) -> laravel::Result<()> {
    let to_copy = || [("product_id", copied.id.into_expr())];

    for id in ids("product_flat", "product_id", product.id).await? {
        replicate("product_flat", id, &to_copy()).await?;
    }

    for (table, related_key) in [
        ("product_channels", "channel_id"),
        ("product_categories", "category_id"),
    ] {
        let related_ids: Vec<u32> = db::table(table)
            .filter(col("product_id").eq(product.id))
            .pluck(related_key)
            .await?;

        super::repository::sync(table, "product_id", related_key, copied.id, &related_ids).await?;
    }

    for id in ids("product_inventories", "product_id", product.id).await? {
        replicate("product_inventories", id, &to_copy()).await?;
    }

    let prices: Vec<(u64, i64, Option<u32>)> = db::table("product_customer_group_prices")
        .filter(col("product_id").eq(product.id))
        .select(["id", "qty", "customer_group_id"])
        .order_by("id")
        .get()
        .await?;

    for (id, qty, customer_group_id) in prices {
        let unique_id = [
            qty.to_string(),
            copied.id.to_string(),
            customer_group_id.map(|group| group.to_string()).unwrap_or_default(),
        ]
        .into_iter()
        .filter(|part| !part.is_empty() && part != "0")
        .collect::<Vec<_>>()
        .join("|");

        replicate(
            "product_customer_group_prices",
            id,
            &[
                ("product_id", copied.id.into_expr()),
                ("unique_id", unique_id.into_expr()),
            ],
        )
        .await?;
    }

    for id in ids("product_images", "product_id", product.id).await? {
        let copied_id = replicate("product_images", id, &to_copy()).await?;

        replicate_translations("product_image_translations", "product_image_id", id, copied_id).await?;

        copy_media("product_images", id, copied_id, copied).await?;
    }

    for id in ids("product_videos", "product_id", product.id).await? {
        let copied_id = replicate("product_videos", id, &to_copy()).await?;

        copy_media("product_videos", id, copied_id, copied).await?;
    }

    db::table("product_relations")
        .insert(Values::new().set("parent_id", product.id).set("child_id", copied.id))
        .await?;

    for id in ids("product_customizable_options", "product_id", product.id).await? {
        let copied_id = replicate("product_customizable_options", id, &to_copy()).await?;

        replicate_translations(
            "product_customizable_option_translations",
            "product_customizable_option_id",
            id,
            copied_id,
        )
        .await?;

        for price_id in ids(
            "product_customizable_option_prices",
            "product_customizable_option_id",
            id,
        )
        .await?
        {
            replicate(
                "product_customizable_option_prices",
                price_id,
                &[("product_customizable_option_id", copied_id.into_expr())],
            )
            .await?;
        }
    }

    match product.r#type.as_str() {
        "configurable" => copy_variants(product, copied).await,
        "bundle" => {
            for id in ids("product_bundle_options", "product_id", product.id).await? {
                replicate("product_bundle_options", id, &to_copy()).await?;
            }

            Ok(())
        }
        "downloadable" => {
            for (table, translations, foreign_key) in [
                (
                    "product_downloadable_links",
                    "product_downloadable_link_translations",
                    "product_downloadable_link_id",
                ),
                (
                    "product_downloadable_samples",
                    "product_downloadable_sample_translations",
                    "product_downloadable_sample_id",
                ),
            ] {
                for id in ids(table, "product_id", product.id).await? {
                    let copied_id = replicate(table, id, &to_copy()).await?;

                    replicate_translations(translations, foreign_key, id, copied_id).await?;
                }
            }

            Ok(())
        }
        "grouped" => {
            for id in ids("product_grouped_products", "product_id", product.id).await? {
                replicate("product_grouped_products", id, &to_copy()).await?;
            }

            Ok(())
        }
        "booking" => copy_booking_products(product, copied).await,
        _ => Ok(()),
    }
}

/// `Configurable::copyRelationships`: the super attributes, and a copy of each variant under the
/// copied product.
async fn copy_variants(product: &Product, copied: &Product) -> laravel::Result<()> {
    for attribute in super_attributes_of(product).await? {
        db::table("product_super_attributes")
            .insert(
                Values::new()
                    .set("product_id", copied.id)
                    .set("attribute_id", attribute.id),
            )
            .await?;
    }

    for variant in Product::query()
        .filter(Product::parent_id.eq(product.id))
        .order_by(Product::id)
        .get()
        .await?
    {
        let copied_variant = Box::pin(copy_product(&variant)).await?;

        db::table("products")
            .filter(col("id").eq(copied_variant.id))
            .update(
                Values::new()
                    .set("parent_id", copied.id)
                    .set("updated_at", laravel::now().timestamp()),
            )
            .await?;
    }

    Ok(())
}

/// `Booking::copyRelationships` and `copyBookingSlots`: each booking product with its slots and
/// event tickets.
async fn copy_booking_products(product: &Product, copied: &Product) -> laravel::Result<()> {
    for id in ids("booking_products", "product_id", product.id).await? {
        let copied_id = replicate("booking_products", id, &[("product_id", copied.id.into_expr())]).await?;

        for table in [
            "booking_product_default_slots",
            "booking_product_appointment_slots",
            "booking_product_rental_slots",
            "booking_product_table_slots",
        ] {
            if let Some(slot_id) = ids(table, "booking_product_id", id).await?.first() {
                replicate(table, *slot_id, &[("booking_product_id", copied_id.into_expr())]).await?;
            }
        }

        for ticket_id in ids("booking_product_event_tickets", "booking_product_id", id).await? {
            replicate(
                "booking_product_event_tickets",
                ticket_id,
                &[("booking_product_id", copied_id.into_expr())],
            )
            .await?;
        }
    }

    Ok(())
}

/// `AbstractType::copyMedia`: the copied media's file, under the copied product's folder.
async fn copy_media(table: &str, id: u64, copied_id: u64, copied: &Product) -> laravel::Result<()> {
    let Some(path) = db::table(table)
        .filter(col("id").eq(id))
        .value::<String>("path")
        .await?
    else {
        return Ok(());
    };

    let file_name = path.rsplit('/').next().unwrap_or_default();
    let copied_path = format!("products/{}/{file_name}", copied.id);

    db::table(table)
        .filter(col("id").eq(copied_id))
        .update(Values::new().set("path", copied_path.clone()))
        .await?;

    storage::make_directory(&format!("products/{}", copied.id)).await?;

    // `Storage::copy` answers false rather than failing when the file is missing.
    if storage::exists(&path).await? {
        storage::copy(&path, &copied_path).await?;
        if table == "product_images" {
            super::media_variants::enqueue(u32::try_from(copied_id).map_err(|e| laravel::Error::msg(e.to_string()))?)
                .await?;
        }
    }

    Ok(())
}

/// The ids of the rows of `table` whose `foreign_key` is `id`, in order.
async fn ids(table: &str, foreign_key: &str, id: impl IntoExpr) -> laravel::Result<Vec<u64>> {
    db::table(table)
        .filter(col(foreign_key).eq(id))
        .order_by("id")
        .pluck("id")
        .await
}

/// `replicateWithTranslations()`'s translations: each translation of the row, for its copy.
async fn replicate_translations(table: &str, foreign_key: &str, id: u64, copied_id: u64) -> laravel::Result<()> {
    for translation_id in ids(table, foreign_key, id).await? {
        replicate(table, translation_id, &[(foreign_key, copied_id.into_expr())]).await?;
    }

    Ok(())
}

/// `$model->replicate()->fill($overrides)` saved: a copy of the row of `table`, without its key,
/// with fresh timestamps and the overrides, under the parent the first override names. Answers
/// the copy's id, the newest row of that parent.
async fn replicate(table: &str, id: u64, overrides: &[(&str, Expr)]) -> laravel::Result<u64> {
    let (columns, selections) = replicated_columns(table, overrides).await?;

    db::table(table)
        .insert_using(columns, db::table(table).select(selections).filter(col("id").eq(id)))
        .await?;

    let (parent_key, parent) = overrides
        .first()
        .ok_or_else(|| laravel::Error::msg("A copy needs the parent it belongs to."))?;

    db::table(table)
        .filter(col(*parent_key).eq(parent.clone()))
        .order_by(col("id").desc())
        .value::<u64>("id")
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("The [{table}] row was not copied.")))
}

/// The columns of `table` but its key, and what a copy selects for each: the override, a fresh
/// timestamp, or the column itself.
async fn replicated_columns(table: &str, overrides: &[(&str, Expr)]) -> laravel::Result<(Vec<String>, Vec<Expr>)> {
    let columns: Vec<String> = db::default_connection()?
        .schema()
        .columns(table)
        .await?
        .into_iter()
        .map(|column| column.name)
        .collect();

    let columns: Vec<String> = columns.into_iter().filter(|column| column != "id").collect();

    let selections = columns
        .iter()
        .map(|column| match overrides.iter().find(|(name, _)| name == column) {
            Some((_, value)) => value.clone(),
            None if matches!(column.as_str(), "created_at" | "updated_at") => laravel::now().timestamp().into_expr(),
            None => col(format!("{table}.{column}")),
        })
        .collect();

    Ok((columns, selections))
}
