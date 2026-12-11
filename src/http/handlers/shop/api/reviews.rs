//! `Webkul\Shop\Http\Controllers\API\ReviewController`: a product's approved reviews, a shopper's
//! new review and the translation of a review.

use laravel::http::UploadedFile;
use laravel::pagination;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::{Value, json};

use super::super::{json, json_resource};
use crate::customer::current_customer;
use crate::events::{ReviewCreated, ReviewCreating};
use crate::http::validation::MimeTypes;
use crate::models::customer::Customer;
use crate::models::product::{Product, ProductReview, ProductReviewAttachment};
use crate::product::product_review_attachments::ReviewAttachmentFile;
use crate::product::product_reviews::{self, NewReview};
use crate::shop::resources::paginated_collection;
use crate::support::core::{self, config::is_truthy};
use crate::support::php;
use crate::support::translator::trans;

/// `ReviewController::STATUS_PENDING`.
const STATUS_PENDING: &str = "pending";

/// `ReviewController::STATUS_APPROVED`.
const STATUS_APPROVED: &str = "approved";

/// The types a review attachment may be.
const ATTACHMENT_TYPES: &[&str] = &[
    "image/bmp",
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/gif",
    "image/svg+xml",
    "video/mp4",
    "video/webm",
    "video/quicktime",
];

/// Port of `ReviewController::censorReviewerName`: each word's first letter, the rest starred.
fn censor_reviewer_name(name: &str) -> String {
    name.split(' ')
        .map(|part| {
            let mut characters = part.chars();

            match characters.next() {
                Some(first) => format!("{first}{}", "*".repeat(characters.count())),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Port of `ProductReviewResource::toArray`.
async fn review_resource(review: &ProductReview, name: String) -> laravel::Result<Value> {
    let attachments = ProductReviewAttachment::query()
        .filter(ProductReviewAttachment::review_id.eq(review.id))
        .order_by(ProductReviewAttachment::id)
        .get()
        .await?;

    let mut images = Vec::with_capacity(attachments.len());
    for attachment in attachments {
        let url = laravel::storage::url(&attachment.path).await?;
        let mut image = serde_json::to_value(&attachment)?;
        image["url"] = json!(url);
        images.push(image);
    }

    let customer = match review.customer_id.and_then(|id| u32::try_from(id).ok()) {
        Some(id) => Customer::find(id).await?,
        None => None,
    };
    let profile = match customer
        .and_then(|customer| customer.image)
        .filter(|image| !image.is_empty())
    {
        Some(image) => json!(laravel::storage::url(&image).await?),
        None => Value::Null,
    };

    let created_at = review.created_at.map(|timestamp| {
        let zoned = timestamp
            .in_tz(&php::timezone())
            .unwrap_or_else(|_| timestamp.in_tz("UTC").expect("UTC"));

        php::date("M d, Y", &zoned)
    });

    Ok(json!({
        "id": review.id,
        "name": name,
        "title": review.title,
        "comment": review.comment,
        "rating": review.rating,
        "images": images,
        "profile": profile,
        "created_at": created_at,
    }))
}

/// `shop.api.products.reviews.index`: the product's approved reviews, eight a page, the reviewers'
/// names censored when the store asks for it.
pub async fn index(Params(id): Params<u32>) -> laravel::Result<Response> {
    let product = Product::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    let per_page = 8;
    let page = pagination::current_page();

    let query = ProductReview::query()
        .filter(ProductReview::product_id.eq(product.id))
        .filter(ProductReview::status.eq(STATUS_APPROVED));

    let total = query.clone().count().await?;
    let reviews = query.order_by(ProductReview::id).for_page(page, per_page).get().await?;

    let censor = is_truthy(
        &core::load()
            .await?
            .config_data("catalog.products.review.censoring_reviewer_name"),
    );

    let mut resources = Vec::with_capacity(reviews.len());
    for review in &reviews {
        let name = if censor {
            censor_reviewer_name(&review.name)
        } else {
            review.name.clone()
        };

        resources.push(review_resource(review, name).await?);
    }

    Ok(Json(paginated_collection(resources, total, per_page, page)?).into_response())
}

/// The review form `store` validates.
#[laravel::input]
pub struct ReviewForm {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(required, max_length(5000))]
    comment: String,
    name: Option<String>,
    #[validate(required, min_value(1), max_value(5))]
    rating: f64,
    #[validate(max_items(5))]
    attachments: Option<Vec<UploadedFile>>,
}

impl ValidatesRequest for ReviewForm {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    /// The reviewer's name, required of a guest, and the attachments' types and sizes.
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let name = if current_customer().await.is_some() {
            vec![Rule::string(), Rule::max_length(255)]
        } else {
            vec![Rule::required(), Rule::string(), Rule::max_length(255)]
        };

        Ok(rules
            .field("name", name)
            .each_value(
                "attachments",
                (
                    Rule::file(),
                    Rule::custom(MimeTypes(ATTACHMENT_TYPES)),
                    Rule::max_kilobytes(10240),
                ),
            )
            .item_label("attachments", trans("shop::app.products.view.reviews.attachments", &[])))
    }
}

/// `shop.api.products.reviews.store`: a pending review of the product by the signed-in customer,
/// or by a guest while the store takes guest reviews.
pub async fn store(Params(id): Params<u32>, request: Request) -> laravel::Result<Response> {
    let customer = current_customer().await;

    let guest_review = core::load().await?.config_data("catalog.products.review.guest_review");

    if customer.is_none() && !is_truthy(&guest_review) {
        laravel::abort!(403, "{}", trans("shop::app.errors.403.title", &[]));
    }

    Product::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    let form: ReviewForm = request.validate().await?;

    let mut attachments = Vec::new();
    for file in form.attachments.unwrap_or_default() {
        attachments.push(ReviewAttachmentFile {
            client_name: file.client_name().to_owned(),
            mime_type: file
                .content_type()
                .or(file.client_content_type())
                .unwrap_or_default()
                .to_owned(),
            contents: file.bytes().await?.to_vec(),
        });
    }

    let name = match &customer {
        Some(customer) => format!(
            "{} {}",
            php::ucfirst(&customer.first_name),
            php::ucfirst(&customer.last_name)
        ),
        None => form.name.unwrap_or_default(),
    };

    ReviewCreating { product_id: id }.dispatch().await?;

    let review = product_reviews::create_with_attachments(NewReview {
        product_id: id,
        customer_id: customer.as_ref().map(|customer| customer.id),
        name,
        title: form.title,
        comment: form.comment,
        rating: form.rating as i32,
        status: STATUS_PENDING.to_owned(),
        attachments,
    })
    .await?;

    ReviewCreated { review }.dispatch().await?;

    Ok(json_resource(json!({
        "message": trans("shop::app.products.view.reviews.success", &[]),
    })))
}

/// `shop.api.products.reviews.translate`: an approved review's comment in the current locale,
/// while Magic AI translates reviews.
pub async fn translate(Params((_product_id, review_id)): Params<(u32, u32)>) -> laravel::Result<Response> {
    let core = core::load().await?;

    if !is_truthy(&core.config_data("magic_ai.general.settings.enabled"))
        || !is_truthy(&core.config_data("magic_ai.storefront_features.review_translation.enabled"))
    {
        return Ok(json(
            StatusCode::FORBIDDEN,
            json!({ "message": trans("shop::app.errors.403.title", &[]) }),
        ));
    }

    let review = ProductReview::find(review_id).await?;

    let Some(review) = review.filter(|review| review.status == STATUS_APPROVED) else {
        return Ok(json(
            StatusCode::BAD_REQUEST,
            json!({ "message": trans("shop::app.products.view.reviews.empty-review", &[]) }),
        ));
    };

    let locale = core
        .current_locale()
        .map(|locale| locale.name.clone())
        .unwrap_or_default();

    match crate::magic_ai::translate(review.comment.as_deref().unwrap_or_default(), &locale).await {
        Ok(content) => Ok(json(StatusCode::OK, json!({ "content": content }))),
        Err(_) => Ok(json(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({ "message": trans("shop::app.errors.500.title", &[]) }),
        )),
    }
}
