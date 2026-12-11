//! Port of `Webkul\Admin\Http\Controllers\Marketing\Communications\SubscriptionController`.

use laravel::model::update;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::admin::data_grids::marketing::communications::newsletter::NewsLetterDataGrid;
use crate::http::handlers::admin::marketing::{InText, message_with_status};
use crate::http::handlers::admin::settings::{datagrid, message};
use crate::models::core::SubscribersList;
use crate::models::customer::Customer;
use crate::support::core::config::is_truthy;
use crate::support::translator::trans;

#[laravel::input]
#[validate(anyone)]
pub struct UpdateSubscription {
    #[validate(required)]
    id: Option<Value>,
    #[validate(required, InText(&["0", "1"]))]
    is_subscribed: Option<Value>,
}

/// `admin.marketing.communications.subscribers.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(NewsLetterDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.marketing.communications.subscribers.index", ()).into_response())
}

/// `admin.marketing.communications.subscribers.edit`: the subscription's details.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let subscriber = SubscribersList::find_or_fail(id).await?;

    Ok(Json(json!({ "data": subscriber })))
}

/// `admin.marketing.communications.subscribers.update`: subscribes or unsubscribes without
/// deleting the subscription, keeping the customer's newsletter flag in step.
pub async fn update(Valid(form): Valid<UpdateSubscription>) -> laravel::Result<Response> {
    let id = match form.id.unwrap_or(Value::Null) {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    };
    let mut subscriber =
        SubscribersList::find_or_fail(id.and_then(|id| u32::try_from(id).ok()).unwrap_or_default()).await?;

    let is_subscribed = form.is_subscribed.as_ref().is_some_and(is_truthy);

    if let Some(customer_id) = subscriber.customer_id
        && let Some(mut customer) = Customer::find(customer_id).await?
    {
        update!(customer {
            subscribed_to_news_letter: is_subscribed
        })
        .await?;
    }

    match update!(subscriber {
        is_subscribed: is_subscribed
    })
    .await
    {
        Ok(_) => Ok(message("admin::app.marketing.communications.subscribers.index.edit.success").into_response()),
        Err(_) => Ok(message_with_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            trans(
                "admin::app.marketing.communications.subscribers.index.edit.update-failed",
                &[],
            ),
        )),
    }
}

/// `admin.marketing.communications.subscribers.delete`: the customer's newsletter flag goes off
/// with the subscription.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    match unsubscribe(id).await {
        Ok(()) => Ok(message("admin::app.marketing.communications.subscribers.delete-success").into_response()),
        Err(error) => {
            tracing::error!("{error}");

            Ok(message_with_status(
                StatusCode::INTERNAL_SERVER_ERROR,
                trans("admin::app.marketing.communications.subscribers.delete-failed", &[]),
            ))
        }
    }
}

async fn unsubscribe(id: u32) -> laravel::Result<()> {
    let subscription = SubscribersList::find_or_fail(id).await?;

    if let Some(customer_id) = subscription.customer_id
        && let Some(mut customer) = Customer::find(customer_id).await?
    {
        update!(customer {
            subscribed_to_news_letter: false
        })
        .await?;
    }

    subscription.delete().await?;

    Ok(())
}
