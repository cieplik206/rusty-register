//! The return request as the customer's RMA pages and emails read it: its attributes with the
//! relations the Blade templates reach for (`additionalFields.customField`, `images`, `order`,
//! `item.orderItem.product`, `item.orderItem.order`, `item.reason`), the product's base image
//! worked out for `product_image()`.

use serde::Serialize;
use serde_json::{Map, Value};

use super::product_image::with_base_image;
use crate::models::product::Product;
use crate::models::rma::{RMA, RMAAdditionalField, RMACustomField, RMAImage, RMAReason};
use crate::models::sales::{Order, OrderItem};
use crate::rma::repository;

fn attributes(model: &impl Serialize) -> laravel::Result<Value> {
    match serde_json::to_value(model)? {
        Value::Object(attributes) => Ok(Value::Object(attributes)),
        _ => Ok(Value::Object(Map::new())),
    }
}

/// `$orderItem` with its `product` (and the product's base image) and its `order`.
async fn order_item_data(order_item: &OrderItem) -> laravel::Result<Value> {
    let mut data = attributes(order_item)?;

    data["product"] = match order_item.product_id {
        Some(product_id) => match Product::find(product_id).await? {
            Some(product) => with_base_image(&product, attributes(&product)?).await?,
            None => Value::Null,
        },
        None => Value::Null,
    };

    data["order"] = match order_item.order_id {
        Some(order_id) => match Order::find(order_id).await? {
            Some(order) => attributes(&order)?,
            None => Value::Null,
        },
        None => Value::Null,
    };

    Ok(data)
}

/// The request with its relations.
pub async fn rma_data(rma: &RMA) -> laravel::Result<Value> {
    let mut data = attributes(rma)?;

    data["order"] = match Order::find(rma.order_id).await? {
        Some(order) => attributes(&order)?,
        None => Value::Null,
    };

    let mut additional_fields = Vec::new();
    for field in RMAAdditionalField::query()
        .filter(RMAAdditionalField::rma_id.eq(Some(rma.id)))
        .get()
        .await?
    {
        let mut field_data = attributes(&field)?;

        field_data["customField"] = match field.rma_custom_field_id {
            Some(custom_field_id) => match RMACustomField::find(custom_field_id).await? {
                Some(custom_field) => attributes(&custom_field)?,
                None => Value::Null,
            },
            None => Value::Null,
        };

        additional_fields.push(field_data);
    }
    data["additionalFields"] = Value::Array(additional_fields);

    let images = RMAImage::query().filter(RMAImage::rma_id.eq(rma.id)).get().await?;
    data["images"] = serde_json::to_value(images)?;

    data["item"] = match repository::item(rma).await? {
        Some(item) => {
            let mut item_data = attributes(&item)?;

            item_data["orderItem"] = match item.order_item_id {
                Some(order_item_id) => match OrderItem::find(order_item_id).await? {
                    Some(order_item) => order_item_data(&order_item).await?,
                    None => Value::Null,
                },
                None => Value::Null,
            };

            item_data["reason"] = match item.rma_reason_id {
                Some(reason_id) => match RMAReason::find(reason_id).await? {
                    Some(reason) => attributes(&reason)?,
                    None => Value::Null,
                },
                None => Value::Null,
            };

            item_data
        }
        None => Value::Null,
    };

    Ok(data)
}
