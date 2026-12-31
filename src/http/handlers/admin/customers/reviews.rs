//! Port of `Webkul\Admin\Http\Controllers\Customers\ReviewController`.

use laravel::db::{self, Values, col};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::admin::data_grids::customers::reviews::ReviewDataGrid;
use crate::events::{ReviewDeleted, ReviewDeleting, ReviewUpdated, ReviewUpdating};
use crate::http::handlers::admin::catalog::{MassDestroyRequest, MassUpdateRequest};
use crate::http::handlers::admin::settings::datagrid;
use crate::models::product::{Product, ProductReview, ProductReviewAttachment};
use crate::product::data::Loader;
use crate::support::core::repositories::fill;
use crate::support::storage;
use crate::support::translator::trans;

fn message(status: StatusCode, message: String) -> Response {
    (status, Json(json!({ "message": message }))).into_response()
}

/// `$product->toArray()`: the columns with the value of each attribute of its family.
async fn product_array(product: &Product) -> laravel::Result<Value> {
    let data = Loader::new().load_flat(product).await?;

    let mut array = match serde_json::to_value(product)? {
        Value::Object(array) => array,
        _ => Map::new(),
    };

    for attribute in data.attributes.iter() {
        array.insert(attribute.code.clone(), data.value(&attribute.code));
    }

    Ok(Value::Object(array))
}

/// `admin.customers.customers.review.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(ReviewDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.customers.reviews.index", json!({})).into_response())
}

/// `admin.customers.customers.review.edit`: the review with its images, its product and its
/// `date`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let review = ProductReview::find_or_fail(id).await?;

    let mut data = match serde_json::to_value(&review)? {
        Value::Object(data) => data,
        _ => Map::new(),
    };

    let images: Vec<Value> = ProductReviewAttachment::query()
        .filter(ProductReviewAttachment::review_id.eq(review.id))
        .get()
        .await?
        .into_iter()
        .map(|image| {
            let mut image_data = match serde_json::to_value(&image) {
                Ok(Value::Object(image_data)) => image_data,
                _ => Map::new(),
            };
            image_data.insert("url".to_owned(), storage::url(&image.path).into());

            Value::Object(image_data)
        })
        .collect();
    data.insert("images".to_owned(), Value::Array(images));

    let product = match Product::find(review.product_id).await? {
        Some(product) => product_array(&product).await?,
        None => Value::Null,
    };
    data.insert("product".to_owned(), product);

    data.insert(
        "date".to_owned(),
        review.created_at.map_or(Value::Null, |created_at| {
            json!(created_at.strftime("%Y-%m-%d").to_string())
        }),
    );

    Ok(Json(json!({ "data": data })))
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateReview {
    #[validate(required, one_of(["approved", "disapproved", "pending"]))]
    status: String,
}

/// Sets the review's status between its events.
async fn update_status(id: u32, status: &Value) -> laravel::Result<()> {
    ReviewUpdating { review_id: id }.dispatch().await?;

    ProductReview::find_or_fail(id).await?;

    db::table("product_reviews")
        .filter(col("id").eq(id))
        .update(fill::set(Values::new(), "status", status).set("updated_at", laravel::now().timestamp()))
        .await?;

    let review = ProductReview::find_or_fail(id).await?;

    ReviewUpdated { review }.dispatch().await
}

/// `admin.customers.customers.review.update`.
pub async fn update(Params(id): Params<u32>, Valid(form): Valid<UpdateReview>) -> laravel::Result<Response> {
    update_status(id, &json!(form.status)).await?;

    Ok(message(
        StatusCode::OK,
        trans("admin::app.customers.reviews.index.edit.update-success", &[]),
    ))
}

/// Deletes the review between its events.
async fn delete(id: u32) -> laravel::Result<()> {
    ReviewDeleting { review_id: id }.dispatch().await?;

    ProductReview::find_or_fail(id).await?;

    db::table("product_reviews").filter(col("id").eq(id)).delete().await?;

    ReviewDeleted { review_id: id }.dispatch().await
}

/// `admin.customers.customers.review.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    match delete(id).await {
        Ok(()) => Ok(message(
            StatusCode::OK,
            trans(
                "admin::app.customers.reviews.index.datagrid.delete-success",
                &[("name", "Review")],
            ),
        )),
        Err(_) => Ok(message(
            StatusCode::INTERNAL_SERVER_ERROR,
            trans("admin::app.response.delete-failed", &[("name", "Review")]),
        )),
    }
}

/// `admin.customers.customers.review.mass_delete`: stops at the first review that can't be
/// deleted.
pub async fn mass_destroy(Valid(form): Valid<MassDestroyRequest>) -> laravel::Result<Response> {
    for id in form.indices {
        if let Err(error) = delete(id).await {
            return Ok(message(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()));
        }
    }

    Ok(message(
        StatusCode::OK,
        trans("admin::app.customers.reviews.index.datagrid.mass-delete-success", &[]),
    ))
}

/// `admin.customers.customers.review.mass_update`: the status of every review named.
pub async fn mass_update(Valid(form): Valid<MassUpdateRequest>) -> laravel::Result<Response> {
    for id in form.indices {
        update_status(id, &form.value).await?;
    }

    Ok(message(
        StatusCode::OK,
        trans("admin::app.customers.reviews.index.datagrid.mass-update-success", &[]),
    ))
}
