//! Port of `packages/Webkul/Rule/src/Helpers/Validator.php`.

use std::cmp::Ordering;

use serde_json::Value;

use crate::models::cart_rule::CartRule;
use crate::models::checkout::{Cart, CartAddress, CartItem, CartPayment};
use crate::models::product::Product;

/// A rule the validator weighs: its conditions and whether all (`1`) or any (`2`) must match.
pub trait RuleConditions {
    fn conditions(&self) -> Option<&Value>;

    fn condition_type(&self) -> i8;
}

impl RuleConditions for CartRule {
    fn conditions(&self) -> Option<&Value> {
        self.conditions.as_ref()
    }

    fn condition_type(&self) -> i8 {
        self.condition_type
    }
}

/// What a rule is validated against: a cart, one of its items, or a product.
#[derive(Clone, Copy)]
pub enum RuleEntity<'a> {
    Cart(&'a Cart),
    CartItem(&'a CartItem),
    Product(&'a Product),
}

/// An entity the validator walks to, owning what it loaded: a cart item's children are loaded
/// from the database.
enum Item<'a> {
    Borrowed(RuleEntity<'a>),
    CartItem(Box<CartItem>),
}

impl Item<'_> {
    fn entity(&self) -> RuleEntity<'_> {
        match self {
            Item::Borrowed(entity) => *entity,
            Item::CartItem(item) => RuleEntity::CartItem(item),
        }
    }
}

/// Port of `Webkul\Rule\Helpers\Validator`.
pub struct Validator;

impl Validator {
    /// Port of `Webkul\Rule\Helpers\Validator::validate`: whether the entity satisfies the rule's
    /// conditions.
    pub async fn validate(&self, rule: &impl RuleConditions, entity: RuleEntity<'_>) -> laravel::Result<bool> {
        let Some(conditions) = rule.conditions().filter(|conditions| is_truthy(conditions)) else {
            return Ok(true);
        };

        let conditions: Vec<&Value> = match conditions {
            Value::Array(conditions) => conditions.iter().collect(),
            Value::Object(conditions) => conditions.values().collect(),
            _ => Vec::new(),
        };

        let mut valid_condition_count = 0;
        let mut total_condition_count = 0;

        for condition in conditions {
            let attribute = condition.get("attribute").unwrap_or(&Value::Null);

            if !is_truthy(attribute) || condition.get("value").is_none_or(Value::is_null) {
                continue;
            }

            if matches!(entity, RuleEntity::Cart(_)) && !display(attribute).contains("cart|") {
                continue;
            }

            total_condition_count += 1;

            match rule.condition_type() {
                1 => {
                    if !self.validate_object(condition, entity).await? {
                        return Ok(false);
                    }

                    valid_condition_count += 1;
                }
                2 if self.validate_object(condition, entity).await? => return Ok(true),
                _ => {}
            }
        }

        Ok(valid_condition_count == total_condition_count)
    }

    /// Port of `Webkul\Rule\Helpers\Validator::getAttributeValue`: the value of the condition's
    /// `cart|…`, `cart_item|…` or `product|…` attribute on the entity.
    pub async fn get_attribute_value(&self, condition: &Value, entity: RuleEntity<'_>) -> laravel::Result<Value> {
        let attribute = display(&condition["attribute"]);
        let mut chunks = attribute.split('|');
        let scope = chunks.next().unwrap_or_default();
        let attribute_code = chunks
            .next()
            .unwrap_or_default()
            .rsplit("::")
            .next()
            .unwrap_or_default()
            .to_owned();

        match scope {
            "cart" => {
                let cart = match entity {
                    RuleEntity::Cart(cart) => Some(cart.clone()),
                    RuleEntity::CartItem(item) => Cart::find(item.cart_id).await?,
                    RuleEntity::Product(_) => None,
                };

                let Some(cart) = cart else {
                    return Ok(Value::Null);
                };

                match attribute_code.as_str() {
                    "postcode" | "state" | "country" => {
                        let address = CartAddress::query()
                            .filter(CartAddress::cart_id.eq(cart.id))
                            .filter(CartAddress::address_type.eq(CartAddress::ADDRESS_TYPE_SHIPPING))
                            .first()
                            .await?;

                        Ok(address.map_or(Value::Null, |address| attribute_of(&address, &attribute_code)))
                    }
                    "shipping_method" => Ok(cart.shipping_method.as_deref().map_or(Value::Null, |method| {
                        Value::String(method.split('_').next().unwrap_or_default().to_owned())
                    })),
                    "payment_method" => {
                        let payment = CartPayment::query()
                            .filter(CartPayment::cart_id.eq(cart.id))
                            .first()
                            .await?;

                        Ok(payment.map_or(Value::Null, |payment| Value::String(payment.method)))
                    }
                    _ => Ok(attribute_of(&cart, &attribute_code)),
                }
            }
            "cart_item" => Ok(match entity {
                RuleEntity::CartItem(item) => attribute_of(item, &attribute_code),
                RuleEntity::Cart(cart) => attribute_of(cart, &attribute_code),
                RuleEntity::Product(product) => attribute_of(product, &attribute_code),
            }),
            "product" => {
                let product = match entity {
                    RuleEntity::Product(product) => Some(product.clone()),
                    RuleEntity::CartItem(item) => Product::find(item.product_id).await?,
                    RuleEntity::Cart(_) => None,
                };

                let Some(product) = product else {
                    return Ok(Value::Null);
                };

                if attribute_code == "category_ids" {
                    return Ok(Value::from(category_ids(&product).await?));
                }

                let value = product_attribute_value(&product, &attribute_code).await?;
                let attribute_type = condition.get("attribute_type").and_then(Value::as_str);

                if !matches!(attribute_type, Some("multiselect" | "checkbox")) {
                    return Ok(value);
                }

                Ok(if is_truthy(&value) {
                    Value::Array(
                        display(&value)
                            .split(',')
                            .map(|part| Value::String(part.to_owned()))
                            .collect(),
                    )
                } else {
                    Value::Array(Vec::new())
                })
            }
            _ => Ok(Value::Null),
        }
    }

    /// Port of `Webkul\Rule\Helpers\Validator::validateAttribute`: whether the value satisfies the
    /// condition's operator and value.
    pub fn validate_attribute(&self, condition: &Value, attribute_value: &Value) -> bool {
        let operator = condition["operator"].as_str().unwrap_or_default();
        let condition_value = &condition["value"];

        let result = match operator {
            "==" | "!=" => match (condition_value, attribute_value) {
                (Value::Array(values), Value::Array(attribute_values)) => intersects(values, attribute_values),
                (Value::Array(_), _) => return false,
                (_, Value::Array(attribute_values)) => {
                    attribute_values.len() == 1 && loose_equals(&attribute_values[0], condition_value)
                }
                _ => loose_equals(attribute_value, condition_value),
            },
            "<=" | ">" => {
                if !is_scalar(attribute_value) {
                    return false;
                }

                matches!(
                    loose_compare(attribute_value, condition_value),
                    Ordering::Less | Ordering::Equal
                )
            }
            ">=" | "<" => {
                if !is_scalar(attribute_value) {
                    return false;
                }

                matches!(
                    loose_compare(attribute_value, condition_value),
                    Ordering::Greater | Ordering::Equal
                )
            }
            "{}" | "!{}" => {
                if is_scalar(attribute_value)
                    && let Value::Array(values) = condition_value
                {
                    let haystack = display(attribute_value).to_lowercase();

                    values
                        .iter()
                        .any(|item| haystack.contains(&display(item).to_lowercase()))
                } else if let Value::Array(values) = condition_value {
                    let Value::Array(attribute_values) = attribute_value else {
                        return false;
                    };

                    intersects(values, attribute_values)
                } else if let Value::Array(attribute_values) = attribute_value {
                    validate_array_values(attribute_values, &display(condition_value))
                } else {
                    display(attribute_value).contains(&display(condition_value))
                }
            }
            _ => false,
        };

        if matches!(operator, "!=" | ">" | "<" | "!{}") {
            return !result;
        }

        result
    }

    /// Port of `Validator::validateObject`: whether the condition holds for the entity or, by the
    /// attribute's scope, one of its children.
    async fn validate_object(&self, condition: &Value, entity: RuleEntity<'_>) -> laravel::Result<bool> {
        for item in all_items(attribute_scope(condition).as_deref(), entity).await? {
            let attribute_value = self.get_attribute_value(condition, item.entity()).await?;

            if self.validate_attribute(condition, &attribute_value) {
                return Ok(true);
            }
        }

        Ok(false)
    }
}

/// Port of `Validator::getAllItems`: the entity alone for a `parent` scope, its children (or
/// itself without any) for a `children` scope, else its children and itself.
async fn all_items<'a>(scope: Option<&str>, entity: RuleEntity<'a>) -> laravel::Result<Vec<Item<'a>>> {
    if scope == Some("parent") {
        return Ok(vec![Item::Borrowed(entity)]);
    }

    let children: Vec<Item<'a>> = match entity {
        RuleEntity::CartItem(item) => CartItem::query()
            .filter(CartItem::parent_id.eq(item.id))
            .order_by(CartItem::id)
            .get()
            .await?
            .into_iter()
            .map(|item| Item::CartItem(Box::new(item)))
            .collect(),
        _ => Vec::new(),
    };

    if scope == Some("children") {
        if children.is_empty() {
            return Ok(vec![Item::Borrowed(entity)]);
        }

        return Ok(children);
    }

    let mut items = children;
    items.push(Item::Borrowed(entity));

    Ok(items)
}

/// Port of `Validator::getAttributeScope`: the `parent` or `children` before `::` in the
/// attribute, if any.
fn attribute_scope(condition: &Value) -> Option<String> {
    let attribute = display(&condition["attribute"]);
    let name = attribute.split('|').nth(1).unwrap_or_default();
    let chunks: Vec<&str> = name.split("::").collect();

    (chunks.len() == 2).then(|| chunks[0].to_owned())
}

/// Port of `Validator::getCategoryIds`: the product's categories with its configurable parent's.
async fn category_ids(product: &Product) -> laravel::Result<Vec<u32>> {
    let mut product_ids = vec![product.id];

    if let Some(parent_id) = product.parent_id {
        product_ids.push(parent_id);
    }

    let mut ids = Vec::new();

    for product_id in product_ids {
        let category_ids: Vec<u32> = laravel::db::table("product_categories")
            .filter(laravel::db::col("product_id").eq(product_id))
            .order_by("category_id")
            .pluck("category_id")
            .await?;

        for id in category_ids {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }

    Ok(ids)
}

/// Port of `Validator::getProductAttributeValue`: the product's value, else its configurable
/// parent's.
async fn product_attribute_value(product: &Product, attribute_code: &str) -> laravel::Result<Value> {
    let value = product_value(product, attribute_code).await?;

    if !value.is_null() {
        return Ok(value);
    }

    let Some(parent) = product.parent_id else {
        return Ok(Value::Null);
    };

    match Product::find(parent).await? {
        Some(parent) => product_value(&parent, attribute_code).await,
        None => Ok(Value::Null),
    }
}

/// `$product->{$code}`: a column of the product, else one of its attribute values.
async fn product_value(product: &Product, attribute_code: &str) -> laravel::Result<Value> {
    let column = attribute_of(product, attribute_code);

    if !column.is_null()
        || matches!(
            attribute_code,
            "id" | "parent_id" | "attribute_family_id" | "additional"
        )
    {
        return Ok(column);
    }

    product.attribute_value(attribute_code).await
}

/// `$model->{$attribute}` of a model's columns.
fn attribute_of(model: &impl serde::Serialize, attribute: &str) -> Value {
    serde_json::to_value(model)
        .ok()
        .and_then(|value| value.get(attribute).cloned())
        .unwrap_or(Value::Null)
}

/// Port of `Validator::validateArrayValues`: whether the value is in the array or a nested one.
fn validate_array_values(attribute_value: &[Value], condition_value: &str) -> bool {
    attribute_value.iter().any(|value| match value {
        Value::String(text) => text == condition_value,
        Value::Array(values) => validate_array_values(values, condition_value),
        _ => false,
    })
}

/// `! empty(array_intersect($a, $b))`.
fn intersects(values: &[Value], attribute_values: &[Value]) -> bool {
    values
        .iter()
        .any(|value| attribute_values.iter().any(|other| display(value) == display(other)))
}

/// PHP's `is_scalar`.
fn is_scalar(value: &Value) -> bool {
    matches!(value, Value::Bool(_) | Value::Number(_) | Value::String(_))
}

/// PHP's truthiness.
fn is_truthy(value: &Value) -> bool {
    !crate::product::data::is_empty(value)
}

/// A value as PHP casts it to a string.
fn display(value: &Value) -> String {
    crate::support::core::config::display(value)
}

/// A value as a number, when PHP 8 compares it numerically.
fn numeric(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
        Value::Null => Some(0.0),
        _ => None,
    }
}

/// PHP 8's `<=>`: numerically when both sides are numeric, else as strings.
fn loose_compare(left: &Value, right: &Value) -> Ordering {
    match (numeric(left), numeric(right)) {
        (Some(left), Some(right)) if !matches!((left.is_nan(), right.is_nan()), (true, _) | (_, true)) => {
            left.partial_cmp(&right).unwrap_or(Ordering::Equal)
        }
        _ => display(left).cmp(&display(right)),
    }
}

/// PHP 8's `==`.
fn loose_equals(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Null, Value::Null) => true,
        (Value::Null, other) | (other, Value::Null) => !is_truthy(other),
        (Value::Bool(flag), other) | (other, Value::Bool(flag)) => *flag == is_truthy(other),
        (Value::String(left), Value::String(right)) => {
            match (left.trim().parse::<f64>(), right.trim().parse::<f64>()) {
                (Ok(left), Ok(right)) => left == right,
                _ => left == right,
            }
        }
        _ => loose_compare(left, right) == Ordering::Equal,
    }
}
