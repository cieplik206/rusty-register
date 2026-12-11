//! Port of `Webkul\Admin\Http\Controllers\Marketing\Communications\EventController`.

use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde_json::{Value, json};

use crate::admin::data_grids::marketing::communications::events::EventDataGrid;
use crate::http::handlers::admin::marketing::{input, message_with_status};
use crate::http::handlers::admin::settings::{datagrid, message};
use crate::marketing::EVENTS;
use crate::models::marketing::Event;
use crate::support::translator::trans;

/// The rules `store` and `update` share.
#[laravel::input]
#[validate(anyone)]
pub struct EventRequest {
    #[validate(required, max_length(255))]
    name: Option<String>,
    #[validate(required)]
    description: Option<String>,
    #[validate(required)]
    date: Option<Date>,
}

impl EventRequest {
    fn data(&self) -> Value {
        json!({
            "name": self.name,
            "description": self.description,
            "date": self.date.map(|date| date.to_string()),
        })
    }
}

/// `admin.marketing.communications.events.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(EventDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.marketing.communications.events.index", ()).into_response())
}

/// `admin.marketing.communications.events.store`.
pub async fn store(Valid(form): Valid<EventRequest>) -> laravel::Result<Json<Value>> {
    EVENTS.create(&form.data()).await?;

    Ok(message(
        "admin::app.marketing.communications.events.index.create.success",
    ))
}

/// `admin.marketing.communications.events.edit`: the event's details; the built-in birthday
/// event (id 1) is not editable.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    if id == 1 {
        return Ok(message("admin::app.marketing.communications.events.edit-error"));
    }

    let event = Event::find_or_fail(id).await?;

    Ok(Json(serde_json::to_value(event)?))
}

/// `admin.marketing.communications.events.update`: the event to update comes as `id`.
pub async fn update(Valid(form): Valid<EventRequest>) -> laravel::Result<Json<Value>> {
    let id = match input("id") {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    };
    let id = id.and_then(|id| u32::try_from(id).ok()).unwrap_or_default();

    Event::find_or_fail(id).await?;

    EVENTS.update(&form.data(), id).await?;

    Ok(message("admin::app.marketing.communications.events.index.edit.success"))
}

/// `admin.marketing.communications.events.delete`: an event a campaign sends on is kept.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    Event::find_or_fail(id).await?;

    let campaigns = db::table("marketing_campaigns")
        .filter(col("marketing_event_id").eq(id))
        .count()
        .await?;

    if campaigns > 0 {
        return Ok(message_with_status(
            StatusCode::BAD_REQUEST,
            trans("admin::app.marketing.communications.events.campaign-associate", &[]),
        ));
    }

    match EVENTS.delete(id).await {
        Ok(()) => Ok(message("admin::app.marketing.communications.events.delete-success").into_response()),
        Err(_) => Ok(message_with_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            trans(
                "admin::app.marketing.communications.events.delete-failed",
                &[("name", "admin::app.marketing.communications.events.index.event")],
            ),
        )),
    }
}
