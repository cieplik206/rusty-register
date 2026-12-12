//! `Webkul\Shop\Http\Controllers\Customer\Account\RMAController`: the customer's return requests,
//! listed, shown, filed, closed, reopened and canceled, with their conversation, photos and
//! attachments.

use std::collections::HashMap;

use crate::support::views::composed as view;
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest, ValidationError};
use serde_json::{Map, Value, json};

use super::super::{input, int};
use super::signed_in_customer;
use crate::http::handlers::admin::settings::datagrid;
use crate::http::validation::{ConfiguredMimeTypes, check, forget_blank_fields};
use crate::models::customer::Customer;
use crate::models::product::Product;
use crate::models::rma::{RMA, RMACustomField, RMACustomFieldOption, RMAImage, RMAItem, RMAMessage, RMAStatus};
use crate::models::sales::Order;
use crate::product::helpers::product_image;
use crate::rma::default_rma_resolution;
use crate::rma::enums::DefaultRmaStatus;
use crate::rma::events::{RmaRequestCreated, RmaRequestCreating, RmaRequestUpdated, RmaRequestUpdating};
use crate::rma::helper::helper;
use crate::rma::images::{ImageField, manage_images};
use crate::rma::repository::{
    can_cancel_rma, can_close_rma, can_reopen_rma, create_additional_fields, is_rma_expired, item,
    reasons_by_resolution_type,
};
use crate::shop::data_grids::orders::number;
use crate::shop::data_grids::rma::{RMADataGrid, RMAOrderDataGrid};
use crate::shop::mail::rma::{CustomerRMARequestNotification, CustomerToAdminConversationNotification, order_customer};
use crate::support::core::{self, config::display};
use crate::support::routes;
use crate::support::stored_file;
use crate::support::translator::trans;
use crate::support::views::rma_data::rma_data;

/// `core()->getConfigData('sales.rma.setting.allowed_file_extension')`, the list `mimetypes:` takes.
async fn allowed_file_types() -> laravel::Result<Vec<String>> {
    let configured = display(
        &core::load()
            .await?
            .config_data("sales.rma.setting.allowed_file_extension"),
    );

    Ok(configured.split(',').map(str::to_owned).collect())
}

/// The customer's request: its order belongs to them, else a 404.
async fn owned_rma(customer: &Customer, id: u32) -> laravel::Result<RMA> {
    let rma = RMA::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    if rma_customer_id(&rma).await? != Some(customer.id) {
        return Err(laravel::abort(404));
    }

    Ok(rma)
}

/// `$rma->order->customer_id`.
async fn rma_customer_id(rma: &RMA) -> laravel::Result<Option<u32>> {
    Ok(Order::find(rma.order_id).await?.and_then(|order| order.customer_id))
}

/// `$this->rmaRepository->findOrFail($id)`.
async fn find_or_fail(id: u32) -> laravel::Result<RMA> {
    RMA::find(id).await?.ok_or_else(|| laravel::abort(404))
}

fn route_to(name: &str, params: Vec<routes::Param>) -> String {
    routes::url(name, params).unwrap_or_default()
}

/// `shop.customers.account.rma.index`: the grid's rows for an ajax request, else the page.
pub async fn index(session: Session, request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        let customer = signed_in_customer(&session).await?;

        return datagrid(RMADataGrid::data_grid(customer.id).await?).await;
    }

    Ok(view("shop.customers.account.rma.index", ()).into_response())
}

/// `shop.customers.account.rma.view`.
pub async fn show(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;
    let rma = owned_rma(&customer, id).await?;

    let can_close = can_close_rma(&rma).await?;
    let can_reopen = can_reopen_rma(&rma).await?;
    let is_expired = is_rma_expired(&rma).await?;

    let rma_status = RMAStatus::find(rma.rma_status_id.unwrap_or_default())
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    Ok(view(
        "shop.customers.account.rma.view",
        json!({
            "rma": rma_data(&rma).await?,
            "canCloseRma": can_close,
            "canReopenRma": can_reopen,
            "isExpired": is_expired,
            "rmaStatus": rma_status,
        }),
    )
    .into_response())
}

/// The enabled custom fields with their options, as the form reads them: `is_required` as the
/// text a tinyint column gives PHP.
pub(crate) async fn custom_attributes() -> laravel::Result<Vec<Value>> {
    let mut attributes = Vec::new();

    for field in RMACustomField::query()
        .filter(RMACustomField::status.eq(Some(true)))
        .get()
        .await?
    {
        let options = RMACustomFieldOption::query()
            .filter(RMACustomFieldOption::rma_custom_field_id.eq(field.id))
            .get()
            .await?;

        let mut data = serde_json::to_value(&field)?;
        data["is_required"] = json!(if field.is_required.unwrap_or_default() {
            "1"
        } else {
            "0"
        });
        data["options"] = serde_json::to_value(options)?;

        attributes.push(data);
    }

    Ok(attributes)
}

/// `shop.customers.account.rma.create`: the orders a request may be filed for, as grid rows for an
/// ajax request, else the page.
pub async fn create(session: Session, request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        let customer = signed_in_customer(&session).await?;

        return datagrid(RMAOrderDataGrid::data_grid(customer.id).await?).await;
    }

    Ok(view(
        "shop.customers.account.rma.create",
        json!({
            "customAttributes": custom_attributes().await?,
            "rmaPlaceholderUrl": product_image::get_placeholder_url("medium").await?,
        }),
    )
    .into_response())
}

/// The photos and the attachment the RMA forms upload, validated as `images.*` and `file`.
#[laravel::input]
pub struct RmaUploads {
    images: Option<Vec<Option<UploadedFile>>>,
    file: Option<UploadedFile>,
}

impl ValidatesRequest for RmaUploads {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    /// `images.*` and `file`: `nullable|file|mimetypes:` the configured types.
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let types = allowed_file_types().await?;

        Ok(rules
            .nullable("images")
            .nullable_items("images")
            .each_value(
                "images",
                (Rule::file(), Rule::custom(ConfiguredMimeTypes(types.clone()))),
            )
            .item_label("images", trans("shop::app.customers.account.rma.create.images", &[]))
            .nullable("file")
            .field("file", vec![Rule::file(), Rule::custom(ConfiguredMimeTypes(types))]))
    }
}

/// `$this->validate(request(), $rules)` over the text fields and the uploads at once: the errors
/// of both, else the uploads.
async fn validate_with_uploads(
    request: &mut Request,
    input: &Value,
    rules: &[(&str, &str)],
) -> laravel::Result<RmaUploads> {
    let mut errors = check(input, rules, &[]).await?;

    forget_blank_fields(request, &["images", "file"]);

    let uploads = match request.validate::<RmaUploads>().await {
        Ok(uploads) => Some(uploads),
        Err(ValidationError::Invalid(upload_errors)) => {
            for (field, messages) in upload_errors.errors() {
                for message in messages {
                    errors.add(field.clone(), message.clone());
                }
            }

            None
        }
        Err(ValidationError::Failed(error)) => return Err(error),
    };

    match uploads {
        Some(uploads) if errors.is_empty() => Ok(uploads),
        _ => Err(errors.into()),
    }
}

/// `shop.customers.account.rma.store`: a request for an item still eligible for one, its quantity
/// held to what the item may still return or cancel.
pub async fn store(session: Session, mut request: Request) -> laravel::Result<Response> {
    let input = input();

    let resolution_rule = format!(
        "required|in:{},{}",
        default_rma_resolution::RETURN,
        default_rma_resolution::CANCEL_ITEMS
    );

    let uploads = validate_with_uploads(
        &mut request,
        &input,
        &[
            ("order_id", "required|exists:orders,id"),
            ("order_item_id", "required"),
            ("rma_qty", "required|integer|min:1"),
            ("resolution_type", &resolution_rule),
            ("rma_reason_id", "required"),
            ("information", "nullable|string"),
            ("package_condition", "nullable|in:open,packed"),
            ("images", "nullable|array|min:1"),
            ("agreement", "accepted"),
        ],
    )
    .await?;

    let customer = signed_in_customer(&session).await?;

    let order = Order::query()
        .filter(Order::id.eq(int(&input["order_id"]) as u32))
        .filter(Order::customer_id.eq(Some(customer.id)))
        .first()
        .await?;

    let create_url = route_to("shop.customers.account.rma.create", vec![]);

    let Some(order) = order else {
        return Ok(Json(json!({
            "messages": trans("shop::app.rma.response.invalid-order", &[]),
            "redirect": create_url,
        }))
        .into_response());
    };

    let order_item_id = int(&input["order_item_id"]);

    let eligible_item = helper()
        .await
        .get_order_items(order.id)
        .await?
        .into_iter()
        .find(|item| int(&item["order_item_id"]) == order_item_id);

    let Some(eligible_item) = eligible_item else {
        return Ok(Json(json!({
            "messages": trans("shop::app.rma.response.invalid-item", &[]),
            "redirect": create_url,
        }))
        .into_response());
    };

    let resolution_type = display(&input["resolution_type"]);

    let resolution_max = if resolution_type == default_rma_resolution::CANCEL_ITEMS {
        int(&eligible_item["forCancelQuantity"])
    } else {
        int(&eligible_item["forReturnQuantity"])
    };

    let max_qty = resolution_max.min(int(&eligible_item["currentQuantity"])).max(0);

    check_or_fail(&input, &[("rma_qty", &format!("integer|min:1|max:{max_qty}"))]).await?;

    let data = Value::Object(
        [
            "order_id",
            "order_item_id",
            "variant",
            "rma_qty",
            "resolution_type",
            "rma_reason_id",
            "information",
            "images",
            "package_condition",
        ]
        .into_iter()
        .filter_map(|key| input.get(key).map(|value| (key.to_owned(), value.clone())))
        .collect::<Map<String, Value>>(),
    );

    RmaRequestCreating { data }.dispatch().await?;

    let optional_text = |key: &str| match &input[key] {
        Value::Null => None,
        value => Some(display(value)),
    };

    let rma = create!(RMA {
        order_id: order.id,
        rma_status_id: Some(DefaultRmaStatus::Pending.value()),
        information: optional_text("information"),
        package_condition: optional_text("package_condition"),
    })
    .await?;

    let variant_id = match &input["variant"] {
        Value::Null => None,
        value if display(value).is_empty() || display(value) == "0" => None,
        value => display(value).parse::<u32>().ok(),
    };

    create!(RMAItem {
        rma_id: Some(rma.id),
        rma_reason_id: display(&input["rma_reason_id"]).parse::<u32>().ok(),
        order_item_id: u32::try_from(order_item_id).ok(),
        variant_id: variant_id,
        quantity: u32::try_from(int(&input["rma_qty"])).unwrap_or_default(),
        resolution: Some(resolution_type),
    })
    .await?;

    create!(RMAMessage {
        rma_id: rma.id,
        message: trans("shop::app.rma.mail.customer-conversation.process", &[]),
        is_admin: Some(true),
    })
    .await?;

    let images: Vec<ImageField> = {
        let mut images = Vec::new();

        for image in uploads.images.unwrap_or_default() {
            images.push(match image {
                Some(file) => ImageField::Upload {
                    name: file.client_name().to_owned(),
                    contents: file.bytes().await?.to_vec(),
                },
                None => ImageField::Empty,
            });
        }

        images
    };

    if images.iter().any(|image| matches!(image, ImageField::Upload { .. })) {
        manage_images(images, &rma).await?;
    }

    if let Value::Object(custom_attributes) = &input["customAttributes"]
        && !custom_attributes.is_empty()
    {
        create_additional_fields(rma.id, custom_attributes).await?;
    }

    RmaRequestCreated { rma: rma.clone() }.dispatch().await?;

    if item(&rma).await?.is_some() {
        if let Some(customer) = order_customer(&rma).await? {
            let mail = CustomerRMARequestNotification {
                customer,
                rma: rma_data(&rma).await?,
            };

            let _ = laravel::mail::queue(mail).await;
        }

        session.flash("success", trans("shop::app.rma.response.create-success", &[]));

        return Ok(Json(json!({
            "redirect": route_to("shop.customers.account.rma.view", vec![rma.id.into()]),
        }))
        .into_response());
    }

    session.flash("error", trans("shop::app.rma.response.invalid-item", &[]));

    Ok(Json(json!({ "redirect": create_url })).into_response())
}

/// [`check`] failing with its errors.
async fn check_or_fail(input: &Value, rules: &[(&str, &str)]) -> laravel::Result<()> {
    let errors = check(input, rules, &[]).await?;

    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}

/// `shop.customers.account.rma.get_order_items`: the order's items a request can be raised for,
/// each with its product's small image and its price in the order's currency.
pub async fn order_items(Params(order_id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let order = Order::query()
        .filter(Order::id.eq(order_id))
        .filter(Order::customer_id.eq(Some(customer.id)))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    let items = helper().await.get_order_items(order_id).await?;

    let mut product_ids: Vec<u32> = items
        .iter()
        .filter_map(|item| item["product_id"].as_u64())
        .filter(|id| *id != 0)
        .map(|id| id as u32)
        .collect();
    product_ids.sort_unstable();
    product_ids.dedup();

    let products: HashMap<u32, Product> = Product::query()
        .filter(Product::id.is_in(product_ids))
        .get()
        .await?
        .into_iter()
        .map(|product| (product.id, product))
        .collect();

    let core = core::load().await?;
    let currency = order.order_currency_code.clone();

    let mut answered = Vec::new();
    for mut item in items {
        let product = item["product_id"].as_u64().and_then(|id| products.get(&(id as u32)));

        item["base_image_url"] = match product {
            Some(product) => product_image::get_product_base_image(product)
                .await?
                .get("small_image_url")
                .cloned()
                .unwrap_or(Value::Null),
            None => Value::Null,
        };

        item["formatted_price"] = json!(core.format_price(Some(number(&item["price"])), currency.as_deref()));

        answered.push(item);
    }

    Ok(Json(Value::Array(answered)).into_response())
}

/// `shop.customers.account.rma.get_resolution_reasons`.
pub async fn resolution_reasons(Params(resolution_type): Params<String>) -> laravel::Result<Response> {
    Ok(Json(reasons_by_resolution_type(&resolution_type).await?).into_response())
}

/// Sets the request's status between `customer.rma.request.update.before` and `.after`.
async fn change_status(rma: RMA, status: DefaultRmaStatus) -> laravel::Result<RMA> {
    RmaRequestUpdating { id: rma.id }.dispatch().await?;

    let mut rma = rma;
    update!(rma {
        rma_status_id: Some(status.value()),
    })
    .await?;

    RmaRequestUpdated { rma: rma.clone() }.dispatch().await?;

    Ok(rma)
}

/// The note the store adds to the conversation.
async fn admin_message(rma_id: u32, key: &str) -> laravel::Result<()> {
    create!(RMAMessage {
        message: trans(key, &[]),
        rma_id: rma_id,
        is_admin: Some(true),
    })
    .await?;

    Ok(())
}

/// `shop.customers.account.rma.update_status`: closes the request as solved, while it may be.
pub async fn update_status(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let input = input();
    let customer = signed_in_customer(&session).await?;

    let rma = find_or_fail(id).await?;

    if rma_customer_id(&rma).await? != Some(customer.id) {
        return Err(laravel::abort(404));
    }

    if is_rma_expired(&rma).await? || !can_close_rma(&rma).await? {
        session.flash("error", trans("shop::app.rma.response.close-not-allowed", &[]));

        return Ok(Redirect::back().into_response());
    }

    if crate::support::core::config::is_truthy(&input["close_rma"]) {
        change_status(rma, DefaultRmaStatus::Solved).await?;

        admin_message(id, "shop::app.rma.mail.customer-conversation.solved").await?;
    }

    session.flash("success", trans("shop::app.rma.response.update-success", &[]));

    Ok(Redirect::back().into_response())
}

/// `shop.customers.account.rma.re_open`: back to pending, while the store takes new requests for
/// canceled or declined ones.
pub async fn reopen(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let input = input();
    let customer = signed_in_customer(&session).await?;

    let rma = find_or_fail(id).await?;

    if rma_customer_id(&rma).await? != Some(customer.id) {
        return Err(laravel::abort(404));
    }

    if is_rma_expired(&rma).await? || !can_reopen_rma(&rma).await? {
        session.flash("error", trans("shop::app.rma.response.reopen-not-allowed", &[]));

        return Ok(Redirect::back().into_response());
    }

    if crate::support::core::config::is_truthy(&input["reopen_rma"]) {
        change_status(rma, DefaultRmaStatus::Pending).await?;

        admin_message(id, "shop::app.rma.mail.customer-conversation.process").await?;
    }

    session.flash("success", trans("shop::app.rma.response.update-success", &[]));

    Ok(Redirect::back().into_response())
}

/// `shop.customers.account.rma.cancel`.
pub async fn cancel(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let rma = find_or_fail(id).await?;

    let message = |key: &str| Ok(Json(json!({ "message": trans(key, &[]) })).into_response());

    if rma_customer_id(&rma).await? != Some(customer.id) {
        return message("shop::app.rma.response.already-cancel");
    }

    if rma.rma_status_id == Some(DefaultRmaStatus::Canceled.value()) {
        return message("shop::app.rma.response.already-cancel");
    }

    if !can_cancel_rma(rma.rma_status_id) {
        return message("shop::app.rma.response.cancel-not-allowed");
    }

    change_status(rma, DefaultRmaStatus::Canceled).await?;

    message("shop::app.rma.response.cancel-success")
}

/// `shop.customers.account.rma.image`: a photo on the customer's own request.
pub async fn image(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let image = RMAImage::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    let owner = match RMA::find(image.rma_id).await? {
        Some(rma) => rma_customer_id(&rma).await?,
        None => None,
    };

    if owner != Some(customer.id) {
        return Err(laravel::abort(404));
    }

    stored_file::inline(image.path.as_deref().unwrap_or_default()).await
}

/// `shop.customers.account.rma.attachment`: the attachment of a message on the customer's own
/// request (`Webkul\RMA\Helpers\Attachment::download`).
pub async fn attachment(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let message = RMAMessage::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    let owner = match RMA::find(message.rma_id).await? {
        Some(rma) => rma_customer_id(&rma).await?,
        None => None,
    };

    if owner != Some(customer.id) {
        return Err(laravel::abort(404));
    }

    let Some(path) = message.attachment_path.filter(|path| !path.is_empty()) else {
        return Err(laravel::abort(404));
    };

    stored_file::download(&path, message.attachment.as_deref()).await
}

/// A message as the conversation reads it, with its `attachment_url`.
fn message_data(message: &RMAMessage) -> laravel::Result<Value> {
    let mut data = serde_json::to_value(message)?;

    data["attachment_url"] = match message.attachment_path.as_deref() {
        Some(path) if !path.is_empty() => json!(route_to(
            "shop.customers.account.rma.attachment",
            vec![message.id.into()]
        )),
        _ => Value::Null,
    };

    Ok(data)
}

/// `shop.customers.account.rma.get_messages`: the request's conversation, newest first, a page at a
/// time.
pub async fn messages(session: Session) -> laravel::Result<Response> {
    let input = input();
    let customer = signed_in_customer(&session).await?;

    let id = u32::try_from(int(&input["id"])).unwrap_or_default();
    let rma = find_or_fail(id).await?;

    if rma_customer_id(&rma).await? != Some(customer.id) {
        return Ok(Json(json!({ "messages": [] })).into_response());
    }

    let per_page = match &input["limit"] {
        Value::Null => 5,
        limit => u64::try_from(int(limit)).unwrap_or_default().max(1),
    };
    let page = u64::try_from(int(&input["page"])).unwrap_or_default().max(1);

    let query = RMAMessage::query().filter(RMAMessage::rma_id.eq(id));
    let total = query.clone().count().await?;

    let page_messages = query
        .order_by(RMAMessage::id.desc())
        .for_page(page, per_page)
        .get()
        .await?
        .iter()
        .map(message_data)
        .collect::<laravel::Result<Vec<Value>>>()?;

    Ok(Json(json!({
        "messages": Paginator::new(page_messages, total, per_page, page),
    }))
    .into_response())
}

/// `shop.customers.account.rma.send_message`: the customer's message, with its attachment stored
/// on the private disk, and a copy to the store admin.
pub async fn send_message(session: Session, mut request: Request) -> laravel::Result<Response> {
    let input = input();

    let uploads = validate_with_uploads(
        &mut request,
        &input,
        &[
            ("rma_id", "required|integer|exists:rma,id"),
            ("message", "nullable|string"),
        ],
    )
    .await?;

    let customer = signed_in_customer(&session).await?;
    let rma = find_or_fail(u32::try_from(int(&input["rma_id"])).unwrap_or_default()).await?;

    let failed =
        || Ok(Json(json!({ "messages": trans("shop::app.customer.signup-form.failed", &[]) })).into_response());

    if rma_customer_id(&rma).await? != Some(customer.id) {
        return failed();
    }

    let mut stored_message = create!(RMAMessage {
        rma_id: rma.id,
        message: display(&input["message"]),
        is_admin: Some(false),
    })
    .await?;

    if let Some(file) = uploads.file {
        let name = match file.extension() {
            Some(extension) => format!("{}.{extension}", laravel::str::random(40)),
            None => laravel::str::random(40),
        };

        let path = file
            .store_as(
                format!("rmas/{}/conversations/{}", stored_message.rma_id, stored_message.id),
                name,
            )
            .disk("private")
            .await?;

        update!(stored_message {
            attachment_path: Some(path),
            attachment: Some(file.client_name().to_owned()),
        })
        .await?;
    }

    if let Some(customer) = order_customer(&rma).await? {
        let mail = CustomerToAdminConversationNotification {
            customer,
            rma_message: serde_json::to_value(&stored_message)?,
        };

        let _ = laravel::mail::queue(mail).await;
    }

    Ok(Json(json!({
        "messages": trans(
            "shop::app.rma.response.send-message",
            &[("name", &trans("shop::app.rma.mail.customer-conversation.message", &[]))],
        ),
    }))
    .into_response())
}
