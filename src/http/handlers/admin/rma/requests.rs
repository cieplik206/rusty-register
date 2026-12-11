//! Port of `Webkul\Admin\Http\Controllers\Sales\RMA\RequestController`: every return request,
//! filed by the admin for an order, moved through its statuses (refunding or canceling its item on
//! the way), reopened, and discussed with the customer.

use laravel::db;
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest, ValidationError};
use serde_json::{Map, Value, json};

use super::input;
use crate::admin::data_grids::rma::order_rma::OrderRMADataGrid;
use crate::admin::data_grids::rma::requests::RMADataGrid;
use crate::events::OrderCanceled;
use crate::http::handlers::admin::settings::datagrid;
use crate::http::handlers::shop::customers::rma::custom_attributes;
use crate::http::handlers::shop::int;
use crate::http::validation::{ConfiguredMimeTypes, check, forget_blank_fields};
use crate::models::product::ProductImage;
use crate::models::rma::{RMA, RMAImage, RMAItem, RMAMessage, RMAStatus};
use crate::models::sales::{Order, OrderItem, OrderPayment, Refund};
use crate::rma::default_rma_resolution;
use crate::rma::enums::DefaultRmaStatus;
use crate::rma::events::{AdminRmaRequestCreated, AdminRmaRequestCreating};
use crate::rma::helper::helper;
use crate::rma::images::{ImageField, manage_images};
use crate::rma::repository::{can_reopen_rma, create_additional_fields, item, reasons_by_resolution_type};
use crate::sales::exceptions::InvalidRefundQuantity;
use crate::sales::refunds::{self, NewRefund, NewRefundItems};
use crate::sales::{order_items, orders};
use crate::shop::data_grids::orders::number;
use crate::shop::mail::rma::{
    AdminToCustomerConversationNotification, CustomerRMARequestNotification, CustomerRMAStatusNotification,
    order_customer,
};
use crate::support::core::{self, config::display, config::is_truthy};
use crate::support::routes;
use crate::support::stored_file;
use crate::support::translator::trans;
use crate::support::views::rma_data::rma_data;

fn route_to(name: &str, params: Vec<routes::Param>) -> String {
    routes::url(name, params).unwrap_or_default()
}

/// `DefaultRMAStatusEnum` as the view reads its cases.
fn status_enum() -> Value {
    json!({
        "PENDING": DefaultRmaStatus::Pending.value(),
        "ACCEPT": DefaultRmaStatus::Accept.value(),
        "AWAITING": DefaultRmaStatus::Awaiting.value(),
        "DISPATCHED_PACKAGE": DefaultRmaStatus::DispatchedPackage.value(),
        "RECEIVED_PACKAGE": DefaultRmaStatus::ReceivedPackage.value(),
        "SOLVED": DefaultRmaStatus::Solved.value(),
        "DECLINED": DefaultRmaStatus::Declined.value(),
        "ITEM_CANCELED": DefaultRmaStatus::ItemCanceled.value(),
        "CANCELED": DefaultRmaStatus::Canceled.value(),
    })
}

/// `admin.sales.rma.requests.index`: the page, or its grid for the page's requests.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(RMADataGrid::data_grid().await?).await;
    }

    Ok(crate::admin_ui::page("admin.sales.rma.returns.index", ()).into_response())
}

/// `$product->base_image_url`: the url of the product's first image.
async fn base_image_url(product_id: u32) -> laravel::Result<Option<String>> {
    let image = ProductImage::query()
        .filter(ProductImage::product_id.eq(product_id))
        .order_by(ProductImage::position)
        .order_by(ProductImage::id)
        .first()
        .await?;

    match image {
        Some(image) => Ok(Some(laravel::storage::url(&image.path).await?)),
        None => Ok(None),
    }
}

/// The request as the admin's page reads it: [`rma_data`] with the `status`, the order's
/// `payment`, and the item's `product` (`hasOneThrough` the order item) with its
/// `base_image_url`.
async fn rma_view_data(rma: &RMA) -> laravel::Result<Value> {
    let mut data = rma_data(rma).await?;

    data["status"] = match rma.rma_status_id {
        Some(status_id) => serde_json::to_value(RMAStatus::find(status_id).await?)?,
        None => Value::Null,
    };

    if data["order"].is_object() {
        let payment = OrderPayment::query()
            .filter(OrderPayment::order_id.eq(Some(rma.order_id)))
            .first()
            .await?;

        data["order"]["payment"] = serde_json::to_value(payment)?;
    }

    if data["item"].is_object() {
        let mut product = data["item"]["orderItem"]["product"].clone();

        if let Some(product_id) = product["id"].as_u64() {
            product["base_image_url"] = json!(base_image_url(product_id as u32).await?);
        }

        data["item"]["product"] = product;
    }

    Ok(data)
}

/// `rmaStatusForRequest($rma)`: the active statuses the request may move to, as `(id, title)`. A
/// pending request is accepted or declined; past that, the order-linked statuses are left to the
/// item's own buttons.
async fn rma_status_for_request(rma: &RMA) -> laravel::Result<Vec<(u32, String)>> {
    let active_ids: Vec<u32> = RMAStatus::query()
        .filter(RMAStatus::status.eq(Some(true)))
        .pluck(RMAStatus::id)
        .await?;

    let ids: Vec<u32> = if rma.rma_status_id == Some(DefaultRmaStatus::Pending.value()) {
        let allowed = [DefaultRmaStatus::Accept.value(), DefaultRmaStatus::Declined.value()];

        active_ids.into_iter().filter(|id| allowed.contains(id)).collect()
    } else {
        let has_cancel = item(rma)
            .await?
            .is_some_and(|item| item.resolution.as_deref() == Some(default_rma_resolution::CANCEL_ITEMS));

        let excluded = if has_cancel {
            vec![
                DefaultRmaStatus::Accept,
                DefaultRmaStatus::Declined,
                DefaultRmaStatus::Pending,
                DefaultRmaStatus::DispatchedPackage,
                DefaultRmaStatus::ReceivedPackage,
                DefaultRmaStatus::Solved,
                DefaultRmaStatus::ItemCanceled,
            ]
        } else {
            vec![
                DefaultRmaStatus::ItemCanceled,
                DefaultRmaStatus::Accept,
                DefaultRmaStatus::Declined,
                DefaultRmaStatus::Pending,
                DefaultRmaStatus::Solved,
                DefaultRmaStatus::ReceivedPackage,
            ]
        };

        active_ids
            .into_iter()
            .filter(|id| !excluded.iter().any(|status| status.value() == *id))
            .collect()
    };

    Ok(RMAStatus::query()
        .filter(RMAStatus::id.is_in(ids))
        .get()
        .await?
        .into_iter()
        .map(|status| (status.id, status.title.unwrap_or_default()))
        .collect())
}

/// `admin.sales.rma.requests.view`: the request, the statuses it may move to and whether it may be
/// reopened.
pub async fn show(Params(id): Params<u32>) -> laravel::Result<Response> {
    let rma = RMA::find_or_fail(id).await?;

    let statuses = rma_status_for_request(&rma).await?;
    let can_reopen = can_reopen_rma(&rma).await?;

    let selected_status = match rma.rma_status_id {
        Some(status_id) if statuses.iter().any(|(id, _)| *id == status_id) => json!(status_id),
        _ => statuses.first().map_or(json!(""), |(id, _)| json!(id)),
    };

    let status_array: Map<String, Value> = statuses
        .iter()
        .map(|(id, title)| (id.to_string(), json!(title)))
        .collect();

    let status_list: Vec<Value> = statuses
        .iter()
        .map(|(id, title)| json!({ "id": id, "title": title }))
        .collect();

    Ok(crate::admin_ui::page(
        "admin.sales.rma.returns.view",
        json!({
            "rma": rma_view_data(&rma).await?,
            "statusArray": status_array,
            "statusList": status_list,
            "selectedStatus": selected_status,
            "canReopenRma": can_reopen,
            "DefaultRMAStatusEnum": status_enum(),
        }),
    )
    .into_response())
}

/// The request as the status email reads it: its `id`, `status` and `order.customer.name`.
async fn status_mail_data(rma: &RMA, customer_name: &str) -> laravel::Result<Value> {
    let mut data = serde_json::to_value(rma)?;

    data["status"] = match rma.rma_status_id {
        Some(status_id) => serde_json::to_value(RMAStatus::find(status_id).await?)?,
        None => Value::Null,
    };

    data["order"] = match Order::find(rma.order_id).await? {
        Some(order) => serde_json::to_value(order)?,
        None => Value::Null,
    };
    data["order"]["customer"] = json!({ "name": customer_name });

    Ok(data)
}

/// `Mail::queue(new CustomerRMAStatusNotification($rma))`, given up on quietly when the request
/// has no customer to write to.
async fn queue_status_mail(rma: &RMA) -> laravel::Result<()> {
    let Some(customer) = order_customer(rma).await? else {
        return Ok(());
    };

    let rma_data = status_mail_data(rma, &customer.1).await?;

    let _ = laravel::mail::queue(CustomerRMAStatusNotification {
        customer,
        rma: rma_data,
    })
    .await;

    Ok(())
}

/// The store's note in the conversation.
async fn admin_message(rma_id: u32, message: String) -> laravel::Result<RMAMessage> {
    create!(RMAMessage {
        message: message,
        rma_id: rma_id,
        is_admin: Some(true),
    })
    .await
}

/// `admin.sales.rma.requests.re_open`: back to pending, while the store takes new requests for
/// canceled or declined ones.
pub async fn re_open(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let input = input();

    let mut rma = RMA::find_or_fail(id).await?;

    if !can_reopen_rma(&rma).await? {
        session.flash(
            "error",
            trans("admin::app.sales.rma.all-rma.view.reopen-not-allowed", &[]),
        );

        return Ok(Redirect::back().into_response());
    }

    if is_truthy(&input["close_rma"]) {
        update!(rma {
            rma_status_id: Some(DefaultRmaStatus::Pending.value()),
        })
        .await?;

        admin_message(id, trans("admin::app.sales.rma.all-rma.view.conversation-process", &[])).await?;

        queue_status_mail(&rma).await?;
    }

    session.flash(
        "success",
        trans("admin::app.sales.rma.all-rma.view.update-success", &[]),
    );

    Ok(Redirect::back().into_response())
}

/// `admin.sales.rma.requests.image`: a photo attached to a request.
pub async fn image(Params(id): Params<u32>) -> laravel::Result<Response> {
    let image = RMAImage::find_or_fail(id).await?;

    stored_file::inline(image.path.as_deref().unwrap_or_default()).await
}

/// `admin.sales.rma.requests.attachment`: the attachment of a message on a request
/// (`Webkul\RMA\Helpers\Attachment::download`).
pub async fn attachment(Params(id): Params<u32>) -> laravel::Result<Response> {
    let message = RMAMessage::find_or_fail(id).await?;

    let Some(path) = message.attachment_path.filter(|path| !path.is_empty()) else {
        return Err(laravel::abort(404));
    };

    stored_file::download(&path, message.attachment.as_deref()).await
}

/// A message as the conversation reads it, with its `attachment_url` on the admin's route.
fn message_data(message: &RMAMessage) -> laravel::Result<Value> {
    let mut data = serde_json::to_value(message)?;

    data["attachment_url"] = match message.attachment_path.as_deref() {
        Some(path) if !path.is_empty() => {
            json!(route_to("admin.sales.rma.requests.attachment", vec![message.id.into()]))
        }
        _ => Value::Null,
    };

    Ok(data)
}

/// `admin.sales.rma.requests.get_messages`: a request's conversation, newest first, a page at a
/// time.
pub async fn get_messages() -> laravel::Result<Response> {
    let input = input();

    let rma_id = u32::try_from(int(&input["id"])).unwrap_or_default();

    let per_page = match &input["limit"] {
        Value::Null => 5,
        limit => u64::try_from(int(limit)).unwrap_or_default().max(1),
    };
    let page = u64::try_from(int(&input["page"])).unwrap_or_default().max(1);

    let query = RMAMessage::query().filter(RMAMessage::rma_id.eq(rma_id));
    let total = query.clone().count().await?;

    let messages = query
        .order_by(RMAMessage::id.desc())
        .for_page(page, per_page)
        .get()
        .await?
        .iter()
        .map(message_data)
        .collect::<laravel::Result<Vec<Value>>>()?;

    Ok(Json(json!({
        "messages": Paginator::new(messages, total, per_page, page),
    }))
    .into_response())
}

/// `core()->getConfigData('sales.rma.setting.allowed_file_extension')`, the list `mimetypes:` takes.
async fn allowed_file_types() -> laravel::Result<Vec<String>> {
    let configured = display(
        &core::load()
            .await?
            .config_data("sales.rma.setting.allowed_file_extension"),
    );

    Ok(configured.split(',').map(str::to_owned).collect())
}

/// The photos and the attachment the admin's RMA forms upload, validated as `images.*` and `file`.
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
            .item_label("images", trans("admin::app.catalog.products.edit.images.title", &[]))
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

/// `admin.sales.rma.requests.send_message`: the admin's message, with its attachment stored on the
/// private disk, and a copy to the customer.
pub async fn send_message(mut request: Request) -> laravel::Result<Response> {
    let input = input();

    let uploads = validate_with_uploads(&mut request, &input, &[]).await?;

    let optional_text = |key: &str| match &input[key] {
        Value::Null => None,
        value => Some(display(value)),
    };

    let mut stored_message = RMAMessage::create()
        .message(display(&input["message"]))
        .rma_id(u32::try_from(int(&input["rma_id"])).unwrap_or_default());

    if input.get("is_admin").is_some() {
        stored_message = stored_message.is_admin(is_truthy(&input["is_admin"]));
    }

    if input.get("attachment_path").is_some() {
        stored_message = stored_message.attachment_path(optional_text("attachment_path"));
    }

    if input.get("attachment").is_some() {
        stored_message = stored_message.attachment(optional_text("attachment"));
    }

    let mut stored_message = stored_message.await?;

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

    if let Some(rma) = RMA::find(stored_message.rma_id).await?
        && let Some(customer) = order_customer(&rma).await?
    {
        let mut rma_message = serde_json::to_value(&stored_message)?;
        rma_message["rma"] = serde_json::to_value(&rma)?;
        rma_message["rma"]["order"] = json!({ "customer": { "name": customer.1 } });

        let _ = laravel::mail::queue(AdminToCustomerConversationNotification { customer, rma_message }).await;
    }

    Ok(Json(json!({
        "message": trans("admin::app.sales.rma.all-rma.view.send-message-success", &[]),
    }))
    .into_response())
}

/// `admin.sales.rma.requests.create`: the orders a request may be filed for, as grid rows for an
/// ajax request, else the form with the enabled custom fields.
pub async fn create(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(OrderRMADataGrid::data_grid().await?).await;
    }

    Ok(crate::admin_ui::page(
        "admin.sales.rma.returns.create",
        json!({ "customAttributes": custom_attributes().await? }),
    )
    .into_response())
}

/// `admin.sales.rma.requests.store`: a request filed by the admin, its quantity held to what the
/// order item may still return or cancel.
pub async fn store(session: Session, mut request: Request) -> laravel::Result<Response> {
    let input = input();

    let uploads = validate_with_uploads(
        &mut request,
        &input,
        &[
            ("order_id", "required|exists:orders,id"),
            ("order_item_id", "required"),
            ("rma_qty", "required|integer|min:1"),
            ("resolution_type", "required"),
            ("rma_reason_id", "required"),
            ("information", "nullable|string"),
            ("images", "nullable|array|min:1"),
        ],
    )
    .await?;

    let order_item_id = u32::try_from(int(&input["order_item_id"])).ok();
    let resolution_type = display(&input["resolution_type"]);

    if let Some(order_item) = match order_item_id {
        Some(order_item_id) => OrderItem::find(order_item_id).await?,
        None => None,
    } {
        let qty = |value: Option<i32>| i64::from(value.unwrap_or_default());

        let max_qty = if resolution_type == default_rma_resolution::CANCEL_ITEMS {
            qty(order_item.qty_ordered) - qty(order_item.qty_invoiced) - qty(order_item.qty_canceled)
        } else {
            qty(order_item.qty_invoiced) - qty(order_item.qty_refunded)
        };

        let rule = format!("integer|min:1|max:{}", max_qty.max(0));
        let errors = check(&input, &[("rma_qty", rule.as_str())], &[]).await?;

        if !errors.is_empty() {
            return Err(errors.into());
        }
    }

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

    AdminRmaRequestCreating { data }.dispatch().await?;

    let optional_text = |key: &str| match &input[key] {
        Value::Null => None,
        value => Some(display(value)),
    };

    let rma = create!(RMA {
        order_id: u32::try_from(int(&input["order_id"])).unwrap_or_default(),
        rma_status_id: Some(DefaultRmaStatus::Pending.value()),
        information: optional_text("information"),
        package_condition: optional_text("package_condition"),
    })
    .await?;

    let variant_id = if is_truthy(&input["variant"]) {
        u32::try_from(int(&input["variant"])).ok()
    } else {
        None
    };

    create!(RMAItem {
        rma_id: Some(rma.id),
        rma_reason_id: u32::try_from(int(&input["rma_reason_id"])).ok(),
        order_item_id: order_item_id,
        variant_id: variant_id,
        quantity: u32::try_from(int(&input["rma_qty"])).unwrap_or_default(),
        resolution: Some(resolution_type),
    })
    .await?;

    admin_message(rma.id, trans("shop::app.rma.mail.customer-conversation.process", &[])).await?;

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

    if images.iter().any(|image| matches!(image, ImageField::Upload { .. })) {
        manage_images(images, &rma).await?;
    }

    let custom_attributes = match &input["customAttributes"] {
        Value::Object(attributes) => attributes.clone(),
        Value::Array(attributes) => attributes
            .iter()
            .enumerate()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect(),
        _ => Map::new(),
    };

    if !custom_attributes.is_empty() {
        create_additional_fields(rma.id, &custom_attributes).await?;
    }

    AdminRmaRequestCreated { rma: rma.clone() }.dispatch().await?;

    if item(&rma).await?.is_some() {
        if let Some(customer) = order_customer(&rma).await? {
            let mail = CustomerRMARequestNotification {
                customer,
                rma: rma_data(&rma).await?,
            };

            let _ = laravel::mail::queue(mail).await;
        }

        session.flash("success", trans("admin::app.sales.rma.create-rma.create-success", &[]));

        return Ok(Json(json!({
            "redirect_url": route_to("admin.sales.rma.requests.view", vec![rma.id.into()]),
        }))
        .into_response());
    }

    session.flash("error", trans("admin::app.sales.rma.create-rma.failed", &[]));

    Ok(Json(json!({
        "redirect_url": route_to("admin.sales.rma.requests.create", vec![]),
    }))
    .into_response())
}

/// `admin.sales.rma.requests.get_order_items`: the order's items a request may be filed for, each
/// with its base price formatted.
pub async fn get_order_items(Params(order_id): Params<u32>) -> laravel::Result<Response> {
    let core = core::load().await?;

    let items: Vec<Value> = helper()
        .await
        .get_order_items(order_id)
        .await?
        .into_iter()
        .map(|mut item| {
            item["formatted_price"] = json!(core.format_base_price(Some(number(&item["base_price"]))));
            item
        })
        .collect();

    Ok(Json(Value::Array(items)).into_response())
}

/// `admin.sales.rma.requests.get_resolution_reasons`.
pub async fn get_resolution_reasons(Params(resolution_type): Params<String>) -> laravel::Result<Response> {
    Ok(Json(reasons_by_resolution_type(&resolution_type).await?).into_response())
}

/// `admin.sales.rma.requests.update_status`: moves the request to the posted status, refunding its
/// item when the package is received and canceling it when the item is canceled.
pub async fn update_status(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let data = input();

    let rma = RMA::find_or_fail(id).await?;

    let total_count: u64 = RMAItem::query()
        .filter(RMAItem::rma_id.eq(Some(id)))
        .get()
        .await?
        .iter()
        .map(|item| u64::from(item.quantity))
        .sum();

    if total_count == 0 {
        finalize_rma_update(rma, &data, &session).await?;

        return Ok(update_success());
    }

    let status_id = int(&data["rma_status_id"]);

    let result = if status_id == i64::from(DefaultRmaStatus::ReceivedPackage.value()) {
        db::transaction(async |_| {
            let refund_data = prepare_refund_data_from_rma_item(&rma, &data).await?;
            let order = Order::find_or_fail(rma.order_id).await?;

            if !process_order_refund(&order, refund_data, &session).await? {
                return Err(laravel::Error::msg(trans(
                    "admin::app.sales.rma.all-rma.view.refund-failed",
                    &[],
                )));
            }

            finalize_rma_update(rma.clone(), &data, &session).await
        })
        .await
    } else if status_id == i64::from(DefaultRmaStatus::ItemCanceled.value()) {
        db::transaction(async |_| {
            cancel_rma_item(&rma).await?;

            finalize_rma_update(rma.clone(), &data, &session).await
        })
        .await
    } else {
        finalize_rma_update(rma, &data, &session).await?;

        return Ok(update_success());
    };

    Ok(match result {
        Ok(()) => update_success(),
        Err(error) => Json(json!({ "error": error.to_string() })).into_response(),
    })
}

fn update_success() -> Response {
    Json(json!({ "messages": trans("admin::app.sales.rma.all-rma.view.update-success", &[]) })).into_response()
}

/// `cancelRmaItem($rma)`: cancels what of the item is not invoiced yet and moves the order to its
/// state.
async fn cancel_rma_item(rma: &RMA) -> laravel::Result<()> {
    if let Some(rma_item) = item(rma).await? {
        let order_item = match rma_item.order_item_id {
            Some(order_item_id) => OrderItem::find(order_item_id).await?,
            None => None,
        };

        let Some(order_item) = order_item else {
            return Ok(());
        };

        cancel_non_invoiced_item(&rma_item, order_item).await?;
    }

    let order = Order::find_or_fail(rma.order_id).await?;

    orders::update_order_status(&order, None).await?;

    OrderCanceled { order }.dispatch().await
}

/// `cancelNonInvoicedItem($rmaItem, $orderItem)`: gives the item's stock back and cancels the
/// requested quantity of what is still cancelable, or the parent's remainder for a child item.
async fn cancel_non_invoiced_item(rma_item: &RMAItem, mut order_item: OrderItem) -> laravel::Result<()> {
    order_items::return_qty_to_product_inventory(&order_item).await?;

    let qty = |value: Option<i32>| value.unwrap_or_default();

    let cancelable_qty =
        (qty(order_item.qty_ordered) - qty(order_item.qty_invoiced) - qty(order_item.qty_canceled)).max(0);

    let quantity = i32::try_from(rma_item.quantity).unwrap_or(i32::MAX).min(cancelable_qty);

    let parent = match order_item.parent_id {
        Some(parent_id) => OrderItem::find(parent_id).await?,
        None => None,
    };

    if qty(order_item.qty_ordered) != 0 {
        let qty_canceled = qty(order_item.qty_canceled) + quantity;
        update!(order_item {
            qty_canceled: Some(qty_canceled),
        })
        .await?;

        if let Some(parent) = parent.filter(|parent| qty(parent.qty_ordered) != 0) {
            cancel_parent_remainder(parent).await?;
        }
    } else {
        let Some(parent) = parent else {
            return Err(laravel::Error::msg("Attempt to read property \"qty_canceled\" on null"));
        };

        cancel_parent_remainder(parent).await?;
    }

    Ok(())
}

/// `$orderItem->parent->qty_canceled += $orderItem->parent->qty_to_cancel`.
async fn cancel_parent_remainder(mut parent: OrderItem) -> laravel::Result<()> {
    let qty_canceled = parent.qty_canceled.unwrap_or_default() + parent.qty_to_cancel();

    update!(parent {
        qty_canceled: Some(qty_canceled),
    })
    .await?;

    Ok(())
}

/// `prepareRefundDataFromRmaItem($rma)`: the item's requested quantity, the posted shipping and no
/// adjustments.
async fn prepare_refund_data_from_rma_item(rma: &RMA, data: &Value) -> laravel::Result<NewRefundItems> {
    let rma_item = item(rma)
        .await?
        .ok_or_else(|| laravel::Error::msg("Attempt to read property \"order_item_id\" on null"))?;

    let shipping = match &data["shipping"] {
        Value::Null => 0.0,
        shipping => number(shipping),
    };

    Ok(NewRefundItems {
        items: vec![(
            rma_item.order_item_id.unwrap_or_default(),
            i32::try_from(rma_item.quantity).unwrap_or(i32::MAX),
        )],
        shipping,
        adjustment_refund: 0.0,
        adjustment_fee: 0.0,
    })
}

/// `processOrderRefund($order, $refundData)`: refunds the order when it may be and the amount is
/// within what it may still refund; otherwise flashes why and answers `false`.
async fn process_order_refund(order: &Order, refund: NewRefundItems, session: &Session) -> laravel::Result<bool> {
    if !order.can_refund().await? {
        session.flash("error", trans("admin::app.sales.refunds.create.creation-error", &[]));

        return Ok(false);
    }

    let summary_data = json!({
        "items": refund.items.iter().map(|(id, qty)| (id.to_string(), json!(qty))).collect::<serde_json::Map<_, _>>(),
        "shipping": refund.shipping,
        "adjustment_refund": refund.adjustment_refund,
        "adjustment_fee": refund.adjustment_fee,
    });

    let totals = match refunds::order_items_refund_summary(&summary_data, order.id).await {
        Ok(totals) => totals,
        Err(error) => {
            if let Some(invalid) = error.downcast_ref::<InvalidRefundQuantity>() {
                session.flash("error", invalid.0.clone());

                return Ok(false);
            }

            return Err(error);
        }
    };

    let adjustments_refunded: f64 = Refund::query()
        .filter(Refund::order_id.eq(order.id))
        .get()
        .await?
        .iter()
        .map(|refund| crate::checkout::float_or_zero(refund.base_adjustment_refund.as_ref()))
        .sum();

    let max_refund_amount = totals["grand_total"]["price"].as_f64().unwrap_or_default() - adjustments_refunded;

    let refund_amount = totals["grand_total"]["price"].as_f64().unwrap_or_default()
        - totals["shipping"]["price"].as_f64().unwrap_or_default()
        + refund.shipping
        + refund.adjustment_refund
        - refund.adjustment_fee;

    if refund_amount == 0.0 {
        session.flash(
            "error",
            trans("admin::app.sales.refunds.create.invalid-refund-amount-error", &[]),
        );

        return Ok(false);
    }

    if refund_amount > max_refund_amount {
        let amount = core::load().await?.format_base_price(Some(max_refund_amount));

        session.flash(
            "error",
            trans(
                "admin::app.sales.refunds.create.refund-limit-error",
                &[("amount", &amount)],
            ),
        );

        return Ok(false);
    }

    refunds::create(NewRefund {
        order_id: order.id,
        refund,
    })
    .await?;

    Ok(true)
}

/// `finalizeRmaUpdate($rma, $data)`: the request takes the posted attributes, the conversation
/// notes its new status, and the customer hears of it.
async fn finalize_rma_update(mut rma: RMA, data: &Value, session: &Session) -> laravel::Result<()> {
    let optional_text = |key: &str| match &data[key] {
        Value::Null => None,
        value => Some(display(value)),
    };

    let mut update = rma.update();

    if data.get("information").is_some() {
        update = update.information(optional_text("information"));
    }

    if data.get("rma_status_id").is_some() {
        update = update.rma_status_id(u32::try_from(int(&data["rma_status_id"])).ok());
    }

    if data.get("order_id").is_some() {
        update = update.order_id(u32::try_from(int(&data["order_id"])).unwrap_or_default());
    }

    if data.get("package_condition").is_some() {
        update = update.package_condition(optional_text("package_condition"));
    }

    update.await?;

    let status_title = match RMA::find_or_fail(rma.id).await?.rma_status_id {
        Some(status_id) => RMAStatus::find_or_fail(status_id).await?.title.unwrap_or_default(),
        None => return Err(laravel::Error::msg("Attempt to read property \"title\" on null")),
    };

    admin_message(
        rma.id,
        trans(
            "admin::app.sales.rma.all-rma.view.status-message",
            &[("id", &rma.id.to_string()), ("status", &status_title)],
        ),
    )
    .await?;

    queue_status_mail(&rma).await?;

    session.flash(
        "success",
        trans("admin::app.sales.rma.all-rma.view.update-success", &[]),
    );

    Ok(())
}
