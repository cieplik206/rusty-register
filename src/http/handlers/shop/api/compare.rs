//! `Webkul\Shop\Http\Controllers\API\CompareController`: the products a shopper compares, kept
//! for a signed-in customer and handed in by a guest's browser.

use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::super::{input, int, json_resource, json_resource_with_status};
use crate::customer::current_customer;
use crate::customer::events::{
    CompareDeletedAll, CompareDeletingAll, CompareItemCreated, CompareItemCreating, CompareItemDeleted,
    CompareItemDeleting,
};
use crate::http::validation::validate;
use crate::models::attribute::{Attribute, AttributeOption, AttributeOptionTranslation};
use crate::models::customer::{CompareItem, Customer};
use crate::models::product::Product;
use crate::product::data::Loader;
use crate::shop::resources::{product_resource, translated};
use crate::support::php;
use crate::support::translator::trans;

/// A comparable attribute with its options' labels, as `getComparableAttributesBelongsToFamily`
/// loads it.
pub struct ComparableAttribute {
    pub attribute: Attribute,
    pub options: Vec<(u32, Option<String>)>,
}

/// Port of `AttributeFamilyRepository::getComparableAttributesBelongsToFamily`: the comparable
/// attributes some family's group holds, but the name and the price.
pub async fn comparable_attributes() -> laravel::Result<Vec<ComparableAttribute>> {
    let mapped: Vec<u32> = db::table("attribute_group_mappings").pluck("attribute_id").await?;

    let attributes = Attribute::query()
        .filter(Attribute::id.is_in(mapped))
        .filter(Attribute::is_comparable.eq(true))
        .order_by(Attribute::id)
        .get()
        .await?;

    let mut comparable = Vec::new();
    for attribute in attributes {
        if ["name", "price"].contains(&attribute.code.as_str()) {
            continue;
        }

        let options = AttributeOption::query()
            .filter(AttributeOption::attribute_id.eq(attribute.id))
            .order_by(AttributeOption::id)
            .get()
            .await?;
        let option_ids: Vec<u32> = options.iter().map(|option| option.id).collect();
        let translations = AttributeOptionTranslation::query()
            .filter(AttributeOptionTranslation::attribute_option_id.is_in(&option_ids))
            .order_by(AttributeOptionTranslation::id)
            .get()
            .await?;

        let options = options
            .iter()
            .map(|option| {
                let own: Vec<&AttributeOptionTranslation> = translations
                    .iter()
                    .filter(|translation| translation.attribute_option_id == option.id)
                    .collect();
                let label = translated(
                    &own,
                    |translation| translation.locale.as_str(),
                    |translation| translation.label.clone(),
                );

                (option.id, label)
            })
            .collect();

        comparable.push(ComparableAttribute { attribute, options });
    }

    Ok(comparable)
}

/// Port of `CompareItemResource::collection($products)`: each product's resource with the
/// comparable attributes' values, option labels joined and tags stripped but where the attribute
/// takes rich text.
async fn compare_item_resources(products: &[Product], customer: Option<&Customer>) -> laravel::Result<Vec<Value>> {
    let attributes = comparable_attributes().await?;

    let mut resources = Vec::with_capacity(products.len());
    for product in products {
        let mut resource = product_resource(product, customer.map(|customer| customer.id)).await?;
        let data = Loader::new().load(product).await?;

        for ComparableAttribute { attribute, options } in &attributes {
            let text = data.text(&attribute.code).unwrap_or_default();

            let value = if ["select", "multiselect", "checkbox"].contains(&attribute.r#type.as_str()) {
                let ids: Vec<&str> = text.split(',').collect();

                options
                    .iter()
                    .filter(|(id, _)| ids.contains(&id.to_string().as_str()))
                    .filter_map(|(_, label)| label.as_deref().filter(|label| !label.is_empty()))
                    .map(php::strip_tags)
                    .collect::<Vec<_>>()
                    .join(", ")
            } else if attribute.enable_wysiwyg {
                resource[attribute.code.as_str()] = data.value(&attribute.code);
                continue;
            } else {
                php::strip_tags(&text)
            };

            resource[attribute.code.as_str()] = json!(value);
        }

        resources.push(resource);
    }

    Ok(resources)
}

/// The products of the ids, as `whereIn('id', $ids)->get()` reads them.
async fn products_of(ids: Vec<u32>) -> laravel::Result<Vec<Product>> {
    Product::query()
        .filter(Product::id.is_in(ids))
        .order_by(Product::id)
        .get()
        .await
}

/// The ids of the products on the customer's compare list.
async fn compared_product_ids(customer: &Customer) -> laravel::Result<Vec<u32>> {
    Ok(CompareItem::query()
        .filter(CompareItem::customer_id.eq(customer.id))
        .order_by(CompareItem::id)
        .get()
        .await?
        .iter()
        .map(|item| item.product_id)
        .collect())
}

/// The signed-in customer, or `abort(401)` with the page's title.
async fn signed_in() -> laravel::Result<Customer> {
    current_customer()
        .await
        .ok_or_else(|| laravel::abort_with(401, trans("shop::app.errors.401.title", &[])))
}

/// `shop.api.compare.index`: the products compared, the customer's list or the ids a guest gave.
pub async fn index() -> laravel::Result<Response> {
    let customer = current_customer().await;

    let product_ids = match &customer {
        Some(customer) => compared_product_ids(customer).await?,
        None => match &input()["product_ids"] {
            Value::Array(ids) => ids.iter().map(|id| int(id) as u32).collect(),
            Value::Object(ids) => ids.values().map(|id| int(id) as u32).collect(),
            Value::Null => Vec::new(),
            id => vec![int(id) as u32],
        },
    };

    let products = products_of(product_ids).await?;

    Ok(json_resource(json!(
        compare_item_resources(&products, customer.as_ref()).await?
    )))
}

/// `shop.api.compare.store`: the product on the customer's compare list.
pub async fn store() -> laravel::Result<Response> {
    let customer = signed_in().await?;

    let input = input();

    validate(&input, &[("product_id", "required|integer|exists:products,id")]).await?;

    let product_id = int(&input["product_id"]) as u32;

    let existing = CompareItem::query()
        .filter(CompareItem::customer_id.eq(customer.id))
        .filter(CompareItem::product_id.eq(product_id))
        .first()
        .await?;

    if existing.is_some() {
        return Ok(json_resource_with_status(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({ "message": trans("shop::app.compare.already-added", &[]) }),
        ));
    }

    CompareItemCreating.dispatch().await?;

    let item = create!(CompareItem {
        customer_id: customer.id,
        product_id: product_id,
    })
    .await?;

    CompareItemCreated { item }.dispatch().await?;

    Ok(json_resource(json!({
        "message": trans("shop::app.compare.item-add-success", &[]),
    })))
}

/// `shop.api.compare.destroy`: the product off the customer's compare list, and what is left on
/// it.
pub async fn destroy() -> laravel::Result<Response> {
    let customer = signed_in().await?;

    let input = input();

    validate(&input, &[("product_id", "required|integer")]).await?;

    let product_id = int(&input["product_id"]);

    CompareItemDeleting { product_id }.dispatch().await?;

    let deleted = match u32::try_from(product_id) {
        Ok(product_id) => {
            CompareItem::query()
                .filter(CompareItem::customer_id.eq(customer.id))
                .filter(CompareItem::product_id.eq(product_id))
                .delete()
                .await?
        }
        Err(_) => 0,
    };

    CompareItemDeleted { product_id }.dispatch().await?;

    if deleted == 0 {
        return Ok(json_resource(json!({
            "message": trans("shop::app.compare.remove-error", &[]),
        })));
    }

    let products = products_of(compared_product_ids(&customer).await?).await?;

    Ok(json_resource(json!({
        "data": compare_item_resources(&products, Some(&customer)).await?,
        "message": trans("shop::app.compare.remove-success", &[]),
    })))
}

/// `shop.api.compare.destroy_all`: the customer's compare list emptied.
pub async fn destroy_all() -> laravel::Result<Response> {
    let customer = signed_in().await?;

    CompareDeletingAll.dispatch().await?;

    let deleted = CompareItem::query()
        .filter(CompareItem::customer_id.eq(customer.id))
        .delete()
        .await?;

    CompareDeletedAll.dispatch().await?;

    if deleted == 0 {
        return Ok(json_resource(json!({
            "message": trans("shop::app.compare.remove-error", &[]),
        })));
    }

    Ok(json_resource(json!({
        "message": trans("shop::app.compare.remove-all-success", &[]),
    })))
}
