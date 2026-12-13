//! Port of `packages/Webkul/Product/src/Type/AbstractType.php` and its product types: what a
//! product's type decides about selling it (`$product->getTypeInstance()`).

use laravel::model::update;
use laravel::numeric::Decimal;
use serde_json::{Map, Value, json};

use super::customizable_files;
use super::data::{Loader, ProductData, to_number};
use super::types;
use crate::models::checkout::{Cart, CartItem};
use crate::models::product::{
    Product, ProductBundleOptionProduct, ProductCustomizableOption, ProductCustomizableOptionPrice,
    ProductCustomizableOptionTranslation, ProductGroupedProduct,
};
use crate::support::core;
use crate::support::translator::{self, trans};

/// Port of `Webkul\Product\Exceptions\InsufficientProductInventoryException`.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct InsufficientProductInventory {
    pub message: String,
}

/// A cart request the product type refuses, with the message `prepareForCart` returns.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct CartRequestRefused {
    pub message: String,
}

/// Port of `Webkul\Product\DataTypes\CartItemValidationResult`.
#[derive(Clone, Debug, Default)]
pub struct CartItemValidationResult {
    pub item_inactive: bool,
    pub cart_invalid: bool,
}

impl CartItemValidationResult {
    /// Port of `CartItemValidationResult::isItemInactive`.
    pub fn is_item_inactive(&self) -> bool {
        self.item_inactive
    }

    /// Port of `CartItemValidationResult::isCartInvalid`.
    pub fn is_cart_invalid(&self) -> bool {
        self.cart_invalid
    }
}

/// `$product->getTypeInstance()`: the product's type, bound to the product.
#[derive(Clone, Debug)]
pub struct TypeInstance {
    pub product: Product,
}

/// Port of `Webkul\Product\Models\Product::getTypeInstance`.
pub fn type_instance(product: &Product) -> TypeInstance {
    TypeInstance {
        product: product.clone(),
    }
}

impl TypeInstance {
    /// The product with what its type reads.
    pub(crate) async fn data(&self) -> laravel::Result<ProductData> {
        core::load().await?;

        Loader::new().load(&self.product).await
    }

    /// Port of `AbstractType::isSaleable`: active, visible in the channel and in stock (or back
    /// orderable).
    pub async fn is_saleable(&self) -> laravel::Result<bool> {
        Ok(types::is_saleable(&self.data().await?))
    }

    /// Port of `AbstractType::haveSufficientQuantity`.
    pub async fn have_sufficient_quantity(&self, qty: i32) -> laravel::Result<bool> {
        Ok(types::have_sufficient_quantity(&self.data().await?, qty))
    }

    /// Port of `AbstractType::totalQuantity`.
    pub async fn total_quantity(&self) -> laravel::Result<i32> {
        Ok(types::total_quantity(&self.data().await?))
    }

    /// Port of `AbstractType::getFinalPrice($qty)`.
    pub async fn final_price(&self, qty: Option<i32>) -> laravel::Result<f64> {
        let data = self.data().await?;
        let (channel_id, group_id) = types::current_pricing().await?;

        Ok(types::final_price_of(&data, qty, channel_id, group_id))
    }

    /// Port of `AbstractType::prepareForCart` (with `Simple` and `Virtual`'s customizable
    /// options): the cart lines the request adds to the cart, or an
    /// [`InsufficientProductInventory`] error beyond the stock.
    pub async fn prepare_for_cart(&self, cart: &Cart, data: Value) -> laravel::Result<Vec<Value>> {
        match self.product.r#type.as_str() {
            "grouped" => return Box::pin(super::composite_cart::prepare_grouped(self, cart, data)).await,
            "bundle" => return Box::pin(super::composite_cart::prepare_bundle(self, cart, data)).await,
            "configurable" => return Box::pin(super::configurable_cart::prepare_configurable(self, cart, data)).await,
            "downloadable" => return Box::pin(super::downloadable_cart::prepare_downloadable(self, cart, data)).await,
            "booking" => return Box::pin(crate::booking_product::cart::prepare_for_cart(self, cart, data)).await,
            _ => {}
        }

        // Each type's preparation is boxed: inline, their futures overflow a server worker's stack.
        Box::pin(self.prepare_own_line(cart, data)).await
    }

    /// `AbstractType::prepareForCart` (with `Simple`'s customizable options): the product's own
    /// cart line.
    pub(crate) async fn prepare_own_line(&self, cart: &Cart, data: Value) -> laravel::Result<Vec<Value>> {
        let product = self.data().await?;
        let mut data = match data {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        let customizable = matches!(self.product.r#type.as_str(), "simple" | "virtual");

        let options = if customizable {
            customizable_options(self.product.id).await?
        } else {
            Vec::new()
        };

        if customizable
            && options.iter().any(|(option, _, _)| option.is_required)
            && is_blank(data.get("customizable_options"))
        {
            return Err(CartRequestRefused {
                message: trans("product::app.checkout.cart.missing-options", &[]),
            }
            .into());
        }

        let quantity = data.get("quantity").and_then(to_number).map_or(1, |qty| qty as i32);
        let mut quantity = self.handle_quantity(quantity);
        data.insert(String::from("quantity"), json!(quantity));

        // `getQtyRequest()`: `Downloadable`'s holds a link at one, the others add the quantity the
        // cart already holds.
        if self.product.r#type == "downloadable" {
            quantity = 1;
            data.insert(String::from("quantity"), json!(quantity));
        } else if let Some(item) = item_by_product(cart, &Value::Object(data.clone())).await? {
            quantity += i32::try_from(item.quantity).unwrap_or(i32::MAX);
            data.insert(String::from("quantity"), json!(quantity));
        }

        if !types::have_sufficient_quantity(&product, quantity) {
            return Err(InsufficientProductInventory {
                message: trans("product::app.checkout.cart.inventory-warning", &[]),
            }
            .into());
        }

        let (channel_id, group_id) = types::current_pricing().await?;
        let mut price = types::final_price_of(&product, None, channel_id, group_id);

        if customizable
            && let Some(requested) = data
                .get("customizable_options")
                .filter(|requested| !is_blank(Some(requested)))
        {
            // The upload stands where PHP keeps the `UploadedFile`, so the option isn't skipped as
            // empty.
            let mut requested = requested.clone();
            for (option, _, _) in options.iter().filter(|(option, _, _)| option.r#type == "file") {
                if let (Some(file), Value::Object(requested)) =
                    (customizable_files::uploaded(option.id), &mut requested)
                {
                    requested.insert(option.id.to_string(), json!([file.client_name()]));
                }
            }

            let mut formatted = format_requested_customizable_options(&options, &requested);

            for option in formatted.iter().filter(|option| option["type"] == "file") {
                let supported: Vec<String> = option["supported_file_extensions"]
                    .as_array()
                    .map(|extensions| extensions.iter().map(core::config::display).collect())
                    .unwrap_or_default();

                if let Some(file) = option["id"]
                    .as_u64()
                    .and_then(|id| customizable_files::uploaded(id as u32))
                    && !customizable_files::is_allowed(&file, &supported).await?
                {
                    return Err(CartRequestRefused {
                        message: trans("product::app.checkout.cart.invalid-file-extension", &[]),
                    }
                    .into());
                }
            }

            for option in formatted.iter_mut().filter(|option| option["type"] == "file") {
                let uploaded = option["id"]
                    .as_u64()
                    .and_then(|id| customizable_files::uploaded(id as u32));

                let label = match uploaded {
                    Some(file) => Value::String(customizable_files::store(&file, cart.id).await?),
                    None => data
                        .get("formatted_customizable_options")
                        .and_then(Value::as_array)
                        .and_then(|stored| stored.iter().find(|stored| loose_equals(&stored["id"], &option["id"])))
                        .map(|stored| stored["prices"][0]["label"].clone())
                        .filter(|label| !label.is_null())
                        .unwrap_or_else(|| Value::String(String::new())),
                };

                option["prices"][0]["label"] = label;
            }

            price += formatted
                .iter()
                .map(|option| option["total_price"].as_f64().unwrap_or(0.0))
                .sum::<f64>();

            data.insert(String::from("formatted_customizable_options"), Value::Array(formatted));
        }

        let core = core::load().await?;
        let converted_price = core.convert_price(price, None).await?;
        let weight = product.number("weight").unwrap_or(0.0);
        let quantity = f64::from(quantity);

        Ok(vec![json!({
            "product_id": self.product.id,
            "sku": self.product.sku,
            "quantity": data["quantity"],
            "name": product.value("name"),
            "price": converted_price,
            "price_incl_tax": converted_price,
            "base_price": price,
            "base_price_incl_tax": price,
            "total": converted_price * quantity,
            "total_incl_tax": converted_price * quantity,
            "base_total": price * quantity,
            "base_total_incl_tax": price * quantity,
            "weight": weight,
            "total_weight": weight * quantity,
            "base_total_weight": weight * quantity,
            "type": self.product.r#type,
            "additional": self.additional_options_for(Value::Object(data)).await?,
        })])
    }

    /// Port of `AbstractType::handleQuantity`: a missing quantity counts as one.
    pub fn handle_quantity(&self, quantity: i32) -> i32 {
        quantity.max(1)
    }

    /// `getAdditionalOptions($data)` of the product's type.
    async fn additional_options_for(&self, data: Value) -> laravel::Result<Value> {
        if self.product.r#type == "bundle" {
            return super::composite_cart::bundle_additional_options(data).await;
        }

        if self.product.r#type == "configurable" {
            return super::configurable_cart::configurable_additional_options(&self.product, data).await;
        }

        if self.product.r#type == "downloadable" {
            return super::downloadable_cart::downloadable_additional_options(self.product.id, data).await;
        }

        if self.product.r#type == "booking" {
            return crate::booking_product::cart::get_cart_item_options(data).await;
        }

        Ok(self.additional_options(data))
    }

    /// Port of `Simple::getAdditionalOptions` and `Virtual::getAdditionalOptions`: the request,
    /// with the attributes the formatted customizable options show.
    pub(crate) fn additional_options(&self, mut data: Value) -> Value {
        let Some(formatted) = data
            .get("formatted_customizable_options")
            .and_then(Value::as_array)
            .filter(|options| !options.is_empty())
            .cloned()
        else {
            return data;
        };

        let locale = translator::locale();
        let fallback = translator::fallback_locale();

        let attributes: Vec<Value> = formatted
            .iter()
            .map(|option| {
                let name = option["label"]
                    .get(&locale)
                    .or_else(|| option["label"].get(&fallback))
                    .cloned()
                    .unwrap_or(Value::Null);
                let prices = option["prices"].as_array().cloned().unwrap_or_default();
                let option_type = option["type"].as_str().unwrap_or_default();

                let label = if matches!(option_type, "checkbox" | "multiselect") {
                    let labels: Vec<String> = prices
                        .iter()
                        .map(|price| core::config::display(&price["label"]))
                        .collect();
                    Value::String(join_with_final(&labels, ", ", " and "))
                } else {
                    prices.first().map_or(Value::Null, |price| price["label"].clone())
                };

                json!({
                    "attribute_type": option_type,
                    "attribute_name": name,
                    "option_label": label,
                })
            })
            .collect();

        data["attributes"] = Value::Array(attributes);
        data
    }

    /// Port of `AbstractType::compareOptions`, `Simple::compareOptions` and
    /// `Bundle::compareOptions`: whether two cart requests are for the same product with the same
    /// options.
    pub async fn compare_cart_options(&self, options1: &Value, options2: &Value) -> laravel::Result<bool> {
        if self.product.r#type == "bundle" {
            return super::composite_cart::compare_bundle_options(options1, options2).await;
        }

        if self.product.r#type == "configurable" {
            return Ok(super::configurable_cart::compare_configurable_options(
                self.product.id,
                options1,
                options2,
            ));
        }

        if self.product.r#type == "downloadable" {
            return Ok(super::downloadable_cart::compare_downloadable_options(
                self.product.id,
                options1,
                options2,
            ));
        }

        if self.product.r#type == "booking" {
            return Ok(crate::booking_product::cart::compare_options(
                self.product.id,
                options1,
                options2,
            ));
        }

        Ok(self.compare_options(options1, options2))
    }

    /// Port of `AbstractType::compareOptions` and `Simple::compareOptions`.
    pub fn compare_options(&self, options1: &Value, options2: &Value) -> bool {
        if matches!(self.product.r#type.as_str(), "simple" | "virtual") {
            let first = options1.get("customizable_options").filter(|value| !value.is_null());
            let second = options2.get("customizable_options").filter(|value| !value.is_null());

            return match (first, second) {
                (Some(first), Some(second)) => loose_equals(first, second),
                (None, None) => same_id(self.product.id, &options2["product_id"]),
                _ => false,
            };
        }

        if !same_id(self.product.id, &options2["product_id"]) {
            return false;
        }

        let first = options1.get("parent_id").filter(|value| !value.is_null());
        let second = options2.get("parent_id").filter(|value| !value.is_null());

        match (first, second) {
            (Some(first), Some(second)) => loose_equals(first, second),
            (None, None) => true,
            _ => false,
        }
    }

    /// Port of `AbstractType::validateCartItem` (and `Simple::validateCartItem`): reprices the cart
    /// item and flags it when its product went inactive.
    pub async fn validate_cart_item(&self, item: &CartItem) -> laravel::Result<CartItemValidationResult> {
        if self.product.r#type == "bundle" {
            return Box::pin(super::composite_cart::validate_bundle_item(item)).await;
        }

        if self.product.r#type == "configurable" {
            return super::configurable_cart::validate_configurable_item(item).await;
        }

        if self.product.r#type == "downloadable" {
            return super::downloadable_cart::validate_downloadable_item(self, item).await;
        }

        if self.product.r#type == "booking" {
            return crate::booking_product::cart::validate_cart_item(self, item).await;
        }

        let mut validation = CartItemValidationResult::default();

        if is_cart_item_inactive(item).await? {
            validation.item_inactive = true;

            return Ok(validation);
        }

        let base_price = self.cart_base_price(item).await?;
        if base_price == item.base_price_incl_tax.to_f64().unwrap_or_default() {
            return Ok(validation);
        }

        let core = core::load().await?;
        let price = core.convert_price(base_price, None).await?;
        let base_total = base_price * f64::from(item.quantity);
        let total = core.convert_price(base_total, None).await?;

        let mut item = item.clone();
        update!(item {
            base_price: decimal(base_price),
            base_price_incl_tax: decimal(base_price),
            price: decimal(price),
            price_incl_tax: decimal(price),
            base_total: decimal(base_total),
            base_total_incl_tax: decimal(base_total),
            total: decimal(total),
            total_incl_tax: decimal(total),
        })
        .await?;

        Ok(validation)
    }

    pub(crate) async fn cart_base_price(&self, item: &CartItem) -> laravel::Result<f64> {
        let product = self.data().await?;
        let (channel_id, group_id) = types::current_pricing().await?;
        let quantity = i32::try_from(item.quantity).unwrap_or(i32::MAX);

        let mut base_price = round(types::final_price_of(&product, Some(quantity), channel_id, group_id), 4);

        if matches!(self.product.r#type.as_str(), "simple" | "virtual")
            && let Some(additional) = item.additional.as_ref()
            && let Some(requested) = additional
                .get("customizable_options")
                .filter(|options| !is_blank(Some(options)))
        {
            let mut requested = requested.clone();

            if let Some(formatted) = additional
                .get("formatted_customizable_options")
                .and_then(Value::as_array)
            {
                for option in formatted {
                    let label = &option["prices"][0]["label"];
                    let id = core::config::display(&option["id"]);

                    if option["type"] == "file" && requested.get(&id).is_some() && !is_blank(Some(label)) {
                        requested[&id][0] = label.clone();
                    }
                }
            }

            let options = customizable_options(self.product.id).await?;
            let formatted = format_requested_customizable_options(&options, &requested);

            base_price += round(
                formatted
                    .iter()
                    .map(|option| option["total_price"].as_f64().unwrap_or(0.0))
                    .sum(),
                4,
            );
        }

        Ok(base_price)
    }

    /// Port of `AbstractType::getCustomerGroupPrice`: the price of the product for the current
    /// customer group at the quantity tier reached.
    pub async fn customer_group_price(&self, product: &Product, qty: i32) -> laravel::Result<f64> {
        core::load().await?;

        let data = Loader::new().load_flat(product).await?;
        let group_id = crate::customer::current_group().await?.id;

        Ok(types::customer_group_price_of(&data, qty, group_id))
    }
}

/// Port of `AbstractType::isCartItemInactive`: the item's product, or a bundle child's or the
/// configurable's chosen variant, is disabled, or the product left the cart's channel.
pub async fn is_cart_item_inactive(item: &CartItem) -> laravel::Result<bool> {
    let Some(product) = Product::find(item.product_id).await? else {
        return Ok(true);
    };

    if !is_truthy(&product.attribute_value("status").await?) {
        return Ok(true);
    }

    let cart_channel_id = Cart::find(item.cart_id).await?.map(|cart| cart.channel_id);

    if !product.is_available_in_channel(cart_channel_id).await? {
        return Ok(true);
    }

    match product.r#type.as_str() {
        "bundle" => {
            for child in CartItem::query().filter(CartItem::parent_id.eq(item.id)).get().await? {
                if let Some(child_product) = Product::find(child.product_id).await?
                    && !is_truthy(&child_product.attribute_value("status").await?)
                {
                    return Ok(true);
                }
            }
        }
        "configurable" => {
            if let Some(child) = CartItem::query()
                .filter(CartItem::parent_id.eq(item.id))
                .first()
                .await?
                && let Some(child_product) = Product::find(child.product_id).await?
                && !is_truthy(&child_product.attribute_value("status").await?)
            {
                return Ok(true);
            }
        }
        _ => {}
    }

    Ok(false)
}

/// Port of `Webkul\Checkout\Cart::getItemByProduct(['additional' => $data])`: the item of the cart
/// already holding the product with the same options.
pub(crate) async fn item_by_product(cart: &Cart, data: &Value) -> laravel::Result<Option<CartItem>> {
    let items = CartItem::query()
        .filter(CartItem::cart_id.eq(cart.id))
        .order_by(CartItem::id)
        .get()
        .await?;

    for item in items {
        let Some(product) = Product::find(item.product_id).await? else {
            continue;
        };
        let additional = item.additional.clone().unwrap_or(Value::Null);

        if type_instance(&product).compare_cart_options(&additional, data).await?
            && data.get("parent_id").is_none_or(Value::is_null)
            && item.parent_id.is_none()
        {
            return Ok(Some(item));
        }
    }

    Ok(None)
}

/// Port of `Simple::isCustomizable` and `Virtual::isCustomizable`: a simple or virtual product
/// that is no variant and belongs to no grouped or bundle product.
pub async fn is_customizable(product: &Product) -> laravel::Result<bool> {
    if !matches!(product.r#type.as_str(), "simple" | "virtual") || product.parent_id.is_some() {
        return Ok(false);
    }

    if ProductGroupedProduct::query()
        .filter(ProductGroupedProduct::associated_product_id.eq(product.id))
        .exists()
        .await?
    {
        return Ok(false);
    }

    Ok(!ProductBundleOptionProduct::query()
        .filter(ProductBundleOptionProduct::product_id.eq(product.id))
        .exists()
        .await?)
}

/// A product's customizable options with their prices and translations, in sort order.
pub async fn customizable_options(
    product_id: u32,
) -> laravel::Result<
    Vec<(
        ProductCustomizableOption,
        Vec<ProductCustomizableOptionPrice>,
        Vec<ProductCustomizableOptionTranslation>,
    )>,
> {
    let options = ProductCustomizableOption::query()
        .filter(ProductCustomizableOption::product_id.eq(product_id))
        .order_by(ProductCustomizableOption::sort_order)
        .order_by(ProductCustomizableOption::id)
        .get()
        .await?;

    let mut loaded = Vec::with_capacity(options.len());

    for option in options {
        let prices = ProductCustomizableOptionPrice::query()
            .filter(ProductCustomizableOptionPrice::product_customizable_option_id.eq(option.id))
            .order_by(ProductCustomizableOptionPrice::id)
            .get()
            .await?;
        let translations = ProductCustomizableOptionTranslation::query()
            .filter(ProductCustomizableOptionTranslation::product_customizable_option_id.eq(option.id))
            .order_by(ProductCustomizableOptionTranslation::id)
            .get()
            .await?;

        loaded.push((option, prices, translations));
    }

    Ok(loaded)
}

/// Port of `Simple::formatRequestedCustomizableOptions`: each requested option of the product with
/// its label, the chosen prices and their total.
fn format_requested_customizable_options(
    options: &[(
        ProductCustomizableOption,
        Vec<ProductCustomizableOptionPrice>,
        Vec<ProductCustomizableOptionTranslation>,
    )],
    requested: &Value,
) -> Vec<Value> {
    let mut formatted = Vec::new();

    for (option, prices, translations) in options {
        let Some(chosen) = requested.get(option.id.to_string()) else {
            continue;
        };

        let labels: Map<String, Value> = translations
            .iter()
            .map(|translation| {
                (
                    translation.locale.clone(),
                    translation.label.clone().map_or(Value::Null, Value::String),
                )
            })
            .collect();

        let first_chosen = chosen.get(0).cloned().unwrap_or(Value::Null);
        let price_of = |price: &ProductCustomizableOptionPrice| price.price.to_f64().unwrap_or_default();

        match option.r#type.as_str() {
            "text" | "textarea" | "date" | "datetime" | "time" | "file" => {
                if !option.is_required && is_blank(Some(&first_chosen)) {
                    continue;
                }

                let Some(option_price) = prices.first() else {
                    continue;
                };

                let mut entry = json!({
                    "id": option.id,
                    "type": option.r#type,
                    "label": labels,
                    "prices": [{
                        "id": option_price.id,
                        "label": first_chosen,
                        "price": price_of(option_price),
                    }],
                    "total_price": price_of(option_price),
                });

                if option.r#type == "file" {
                    entry["supported_file_extensions"] = Value::Array(
                        option
                            .supported_file_extensions
                            .as_deref()
                            .unwrap_or_default()
                            .split(',')
                            .map(str::trim)
                            .filter(|extension| !extension.is_empty())
                            .map(|extension| Value::String(extension.to_owned()))
                            .collect(),
                    );
                }

                formatted.push(entry);
            }
            "checkbox" | "radio" | "select" | "multiselect" => {
                let chosen_ids: Vec<Value> = match chosen {
                    Value::Array(ids) => ids.clone(),
                    Value::Object(map) => map.values().cloned().collect(),
                    other => vec![other.clone()],
                };

                if !option.is_required && (chosen_ids.is_empty() || is_blank(Some(chosen))) {
                    continue;
                }

                if chosen_ids.iter().any(|id| to_number(id) == Some(0.0)) {
                    continue;
                }

                let chosen_prices: Vec<&ProductCustomizableOptionPrice> = prices
                    .iter()
                    .filter(|price| chosen_ids.iter().any(|id| to_number(id) == Some(f64::from(price.id))))
                    .collect();

                formatted.push(json!({
                    "id": option.id,
                    "type": option.r#type,
                    "label": labels,
                    "prices": chosen_prices
                        .iter()
                        .map(|price| json!({
                            "id": price.id,
                            "label": price.label,
                            "price": price_of(price),
                        }))
                        .collect::<Vec<_>>(),
                    "total_price": chosen_prices.iter().map(|price| price_of(price)).sum::<f64>(),
                }));
            }
            _ => {}
        }
    }

    formatted
}

/// PHP's `empty()` of a request value.
pub(crate) fn is_blank(value: Option<&Value>) -> bool {
    value.is_none_or(super::data::is_empty)
}

/// PHP's truthiness of a stored value.
fn is_truthy(value: &Value) -> bool {
    !super::data::is_empty(value)
}

/// Whether the request names the product's id (PHP's `==`).
fn same_id(product_id: u32, value: &Value) -> bool {
    to_number(value) == Some(f64::from(product_id))
}

/// PHP's `==` of two request values: numeric strings equal their numbers, arrays and objects
/// compare by key.
pub(crate) fn loose_equals(first: &Value, second: &Value) -> bool {
    match (first, second) {
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| loose_equals(a, b)),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| loose_equals(value, other)))
        }
        (Value::Array(a), Value::Object(b)) | (Value::Object(b), Value::Array(a)) => {
            a.len() == b.len()
                && a.iter().enumerate().all(|(index, value)| {
                    b.get(&index.to_string())
                        .is_some_and(|other| loose_equals(value, other))
                })
        }
        (a, b) => match (to_number(a), to_number(b)) {
            (Some(a), Some(b)) if !matches!((first, second), (Value::String(_), Value::String(_))) => a == b,
            _ => core::config::display(a) == core::config::display(b),
        },
    }
}

/// `Collection::join($glue, $finalGlue)`.
fn join_with_final(items: &[String], glue: &str, final_glue: &str) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{}{final_glue}{last}", rest.join(glue)),
    }
}

/// PHP's `round($value, $precision)`.
pub(crate) fn round(value: f64, precision: i32) -> f64 {
    let factor = 10f64.powi(precision);
    (value * factor).round() / factor
}

/// A price as the decimal columns store it.
pub(crate) fn decimal(value: f64) -> Decimal {
    Decimal::try_from(value).unwrap_or_default()
}
