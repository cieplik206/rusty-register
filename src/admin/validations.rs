//! Port of `Webkul\Admin\Validations\*`: the custom rules of the admin forms.

use laravel::db::{self, col};
use laravel::validation::{Field, InputValue, RuleError, ValidationRule};

use crate::http::input::Submitted;
use crate::product::search::find_product_by_slug;
use crate::support::translator::trans;

/// Port of `Webkul\Admin\Validations\ProductCategoryUniqueSlug`: a slug no category and no product
/// holds, other than the record of `id` in `table` (`category_translations` or `products`), and
/// none of the reserved ones.
pub struct ProductCategoryUniqueSlug {
    table: Option<&'static str>,
    id: Option<u32>,
}

impl ProductCategoryUniqueSlug {
    /// `ProductCategoryUniqueSlug::$reservedSlugs`.
    const RESERVED_SLUGS: [&str; 1] = ["categories"];

    pub fn new(table: Option<&'static str>, id: Option<u32>) -> Self {
        Self { table, id }
    }

    /// `isSlugExistsInCategories`.
    async fn exists_in_categories(&self, slug: &str) -> laravel::Result<bool> {
        let query = db::table("category_translations").filter(col("slug").eq(slug));

        match (self.table, self.id) {
            (Some("category_translations"), Some(id)) => query.filter(col("category_id").ne(id)).exists().await,
            _ => query.exists().await,
        }
    }

    /// `isSlugExistsInProducts`.
    async fn exists_in_products(&self, slug: &str) -> laravel::Result<bool> {
        let product_id = find_product_by_slug(slug).await?;

        Ok(match (product_id, self.table, self.id) {
            (Some(product_id), Some("products"), Some(id)) => product_id != id,
            (product_id, _, _) => product_id.is_some(),
        })
    }
}

impl ValidationRule for ProductCategoryUniqueSlug {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let slug = match field.value.map(Submitted::of) {
            Some(Submitted::String(slug)) => slug.to_owned(),
            Some(Submitted::Number(number)) => number.to_string(),
            _ => return Ok(()),
        };

        if Self::RESERVED_SLUGS.contains(&slug.as_str()) {
            return Err(field.reject(trans("admin::app.validations.slug-reserved", &[])));
        }

        if self.exists_in_categories(&slug).await? || self.exists_in_products(&slug).await? {
            return Err(field.reject(trans("admin::app.validations.slug-being-used", &[])));
        }

        Ok(())
    }
}

/// Port of `Webkul\Admin\Validations\ConfigurableUniqueSku`: a variant sku no product holds other
/// than the configurable's own variants (`current_ids`), and not repeated among the posted
/// `variants`.
pub struct ConfigurableUniqueSku {
    pub current_ids: Vec<u32>,
}

impl ConfigurableUniqueSku {
    pub fn new(current_ids: Vec<u32>) -> Self {
        Self { current_ids }
    }
}

impl ValidationRule for ConfigurableUniqueSku {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let requested_skus = requested_variant_skus(field.get("variants"));

        let taken = !requested_skus.is_empty()
            && db::table("products")
                .filter(col("sku").is_in(requested_skus.as_slice()))
                .filter(!col("id").is_in(self.current_ids.as_slice()))
                .exists()
                .await
                .map_err(|_| field.reject(already_taken(field.name)))?;

        let mut unique = requested_skus.clone();
        unique.sort();
        unique.dedup();

        if taken || unique.len() != requested_skus.len() {
            return Err(field.reject(already_taken(field.name)));
        }

        Ok(())
    }
}

/// `admin::app.catalog.products.index.already-taken` for the field.
fn already_taken(name: &str) -> String {
    trans("admin::app.catalog.products.index.already-taken", &[("name", name)])
}

/// `collect(request()->input('variants'))->pluck('sku')`: each posted variant's sku.
fn requested_variant_skus(variants: Option<&InputValue>) -> Vec<String> {
    let variants: Vec<&InputValue> = match variants.map(Submitted::of) {
        Some(Submitted::Array(items)) => items.iter().collect(),
        Some(Submitted::Object(items)) => items.values().collect(),
        _ => Vec::new(),
    };

    variants
        .into_iter()
        .filter_map(|variant| match Submitted::of(variant) {
            Submitted::Object(variant) => variant.get("sku"),
            _ => None,
        })
        .map(|sku| match Submitted::of(sku) {
            Submitted::String(sku) => sku.to_owned(),
            Submitted::Number(number) => number.as_str().to_owned(),
            _ => String::new(),
        })
        .collect()
}
