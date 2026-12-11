//! Port of `Webkul\Admin\Http\Controllers\Marketing\Communications\CampaignController`.

use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde_json::{Map, Value, json};

use crate::admin::data_grids::marketing::communications::campaigns::CampaignDataGrid;
use crate::http::handlers::admin::marketing::{InText, input_is_truthy, message_with_status};
use crate::http::handlers::admin::settings::{datagrid, message};
use crate::marketing::CAMPAIGNS;
use crate::models::customer::CustomerGroup;
use crate::models::marketing::{Campaign, Event, Template};
use crate::support::translator::trans;
use crate::support::{core, routes};

/// The fields `store` and `update` validate.
#[laravel::input]
#[validate(anyone)]
pub struct CampaignRequest {
    #[validate(required, max_length(255))]
    name: Option<String>,
    #[validate(required, max_length(255))]
    subject: Option<String>,
    #[validate(required)]
    marketing_template_id: Option<Value>,
    #[validate(required)]
    marketing_event_id: Option<Value>,
    #[validate(required)]
    channel_id: Option<Value>,
    #[validate(required)]
    customer_group_id: Option<Value>,
    /// `sometimes|required|in:0,1`, a rule of `store` only.
    #[validate(required, InText(&["0", "1"]))]
    status: Sometimes<Value>,
}

impl CampaignRequest {
    /// `$this->validate(...)`'s result: the validated fields, `status` only when sent.
    fn validated(self) -> Map<String, Value> {
        let mut data = Map::new();
        data.insert("name".to_owned(), json!(self.name));
        data.insert("subject".to_owned(), json!(self.subject));
        data.insert("marketing_template_id".to_owned(), json!(self.marketing_template_id));
        data.insert("marketing_event_id".to_owned(), json!(self.marketing_event_id));
        data.insert("channel_id".to_owned(), json!(self.channel_id));
        data.insert("customer_group_id".to_owned(), json!(self.customer_group_id));

        if let Some(status) = self.status.present() {
            data.insert("status".to_owned(), status.clone());
        }

        data
    }
}

/// The update action's rules, which leave `status` out.
#[laravel::input]
#[validate(anyone)]
pub struct UpdateCampaignRequest {
    #[validate(required, max_length(255))]
    name: Option<String>,
    #[validate(required, max_length(255))]
    subject: Option<String>,
    #[validate(required)]
    marketing_template_id: Option<Value>,
    #[validate(required)]
    marketing_event_id: Option<Value>,
    #[validate(required)]
    channel_id: Option<Value>,
    #[validate(required)]
    customer_group_id: Option<Value>,
}

/// `findByField('status', 'active')` of the templates, and every event, channel and customer
/// group, which the campaign forms list.
async fn form_data() -> laravel::Result<Map<String, Value>> {
    let templates = Template::query().filter(Template::status.eq("active")).get().await?;
    let events = Event::query().get().await?;
    let customer_groups = CustomerGroup::query().get().await?;

    let mut data = Map::new();
    data.insert("templates".to_owned(), serde_json::to_value(templates)?);
    data.insert("events".to_owned(), serde_json::to_value(events)?);
    data.insert(
        "channels".to_owned(),
        serde_json::to_value(core::current().all_channels())?,
    );
    data.insert("customerGroups".to_owned(), serde_json::to_value(customer_groups)?);

    Ok(data)
}

/// `admin.marketing.communications.campaigns.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(CampaignDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.marketing.communications.campaigns.index", ()).into_response())
}

/// `admin.marketing.communications.campaigns.create`.
pub async fn create() -> laravel::Result<Response> {
    Ok(crate::admin_ui::page("admin.marketing.communications.campaigns.create", form_data().await?).into_response())
}

/// `admin.marketing.communications.campaigns.store`.
pub async fn store(session: Session, Valid(form): Valid<CampaignRequest>) -> laravel::Result<Redirect> {
    CAMPAIGNS.create(&Value::Object(form.validated())).await?;

    session.flash(
        "success",
        trans("admin::app.marketing.communications.campaigns.create-success", &[]),
    );

    routes::redirect("admin.marketing.communications.campaigns.index")
}

/// `admin.marketing.communications.campaigns.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    let campaign = Campaign::find_or_fail(id).await?;

    let mut data = form_data().await?;
    data.insert("campaign".to_owned(), serde_json::to_value(campaign)?);

    Ok(crate::admin_ui::page("admin.marketing.communications.campaigns.edit", data).into_response())
}

/// `admin.marketing.communications.campaigns.update`: a form without `status` turns the
/// campaign off.
pub async fn update(
    session: Session,
    Params(id): Params<u32>,
    Valid(form): Valid<UpdateCampaignRequest>,
) -> laravel::Result<Redirect> {
    Campaign::find_or_fail(id).await?;

    let data = json!({
        "name": form.name,
        "subject": form.subject,
        "marketing_template_id": form.marketing_template_id,
        "marketing_event_id": form.marketing_event_id,
        "channel_id": form.channel_id,
        "customer_group_id": form.customer_group_id,
        "status": i32::from(input_is_truthy("status")),
    });

    CAMPAIGNS.update(&data, id).await?;

    session.flash(
        "success",
        trans("admin::app.marketing.communications.campaigns.update-success", &[]),
    );

    routes::redirect("admin.marketing.communications.campaigns.index")
}

/// `admin.marketing.communications.campaigns.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let deleted = match Campaign::find(id).await {
        Ok(Some(_)) => CAMPAIGNS.delete(id).await.is_ok(),
        _ => false,
    };

    if deleted {
        return Ok(message("admin::app.marketing.communications.campaigns.delete-success").into_response());
    }

    Ok(message_with_status(
        StatusCode::INTERNAL_SERVER_ERROR,
        trans(
            "admin::app.marketing.communications.campaigns.delete-failed",
            &[("name", "admin::app.marketing.communications.campaigns.email-campaign")],
        ),
    ))
}
