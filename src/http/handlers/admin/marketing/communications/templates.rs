//! Port of `Webkul\Admin\Http\Controllers\Marketing\Communications\TemplateController`.

use laravel::db::{self, col};
use laravel::prelude::*;
use serde_json::json;

use crate::admin::data_grids::marketing::communications::email_templates::EmailTemplateDataGrid;
use crate::http::handlers::admin::marketing::message_with_status;
use crate::http::handlers::admin::settings::{datagrid, message};
use crate::marketing::TEMPLATES;
use crate::models::marketing::Template;
use crate::support::routes;
use crate::support::translator::trans;

/// The rules `store` and `update` share.
#[laravel::input]
#[validate(anyone)]
pub struct TemplateRequest {
    #[validate(required, max_length(255))]
    name: Option<String>,
    #[validate(required, one_of(["active", "inactive", "draft"]))]
    status: Option<String>,
    #[validate(required)]
    content: Option<String>,
}

impl TemplateRequest {
    /// `request()->only(['name', 'status', 'content'])` with the content run through
    /// `clean_content`.
    fn data(self) -> serde_json::Value {
        json!({
            "name": self.name,
            "status": self.status,
            "content": crate::support::core::clean_content::clean_content(&self.content.unwrap_or_default()),
        })
    }
}

/// `admin.marketing.communications.email_templates.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(EmailTemplateDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.marketing.communications.templates.index", ()).into_response())
}

/// `admin.marketing.communications.email_templates.create`.
pub async fn create() -> laravel::Result<Response> {
    Ok(crate::admin_ui::page("admin.marketing.communications.templates.create", ()).into_response())
}

/// `admin.marketing.communications.email_templates.store`.
pub async fn store(session: Session, Valid(form): Valid<TemplateRequest>) -> laravel::Result<Redirect> {
    TEMPLATES.create(&form.data()).await?;

    session.flash(
        "success",
        trans(
            "admin::app.marketing.communications.templates.create.create-success",
            &[],
        ),
    );

    routes::redirect("admin.marketing.communications.email_templates.index")
}

/// `admin.marketing.communications.email_templates.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    let template = Template::find_or_fail(id).await?;

    Ok(crate::admin_ui::page(
        "admin.marketing.communications.templates.edit",
        json!({ "template": template }),
    )
    .into_response())
}

/// `admin.marketing.communications.email_templates.update`.
pub async fn update(
    session: Session,
    Params(id): Params<u32>,
    Valid(form): Valid<TemplateRequest>,
) -> laravel::Result<Redirect> {
    Template::find_or_fail(id).await?;

    TEMPLATES.update(&form.data(), id).await?;

    session.flash(
        "success",
        trans("admin::app.marketing.communications.templates.edit.update-success", &[]),
    );

    routes::redirect("admin.marketing.communications.email_templates.index")
}

/// `admin.marketing.communications.email_templates.delete`: a template a campaign sends is kept.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    Template::find_or_fail(id).await?;

    let campaigns = db::table("marketing_campaigns")
        .filter(col("marketing_template_id").eq(id))
        .count()
        .await?;

    if campaigns > 0 {
        return Ok(message_with_status(
            StatusCode::BAD_REQUEST,
            trans("admin::app.marketing.communications.templates.campaign-associate", &[]),
        ));
    }

    match TEMPLATES.delete(id).await {
        Ok(()) => Ok(message("admin::app.marketing.communications.templates.delete-success").into_response()),
        Err(_) => Ok(message_with_status(
            StatusCode::BAD_REQUEST,
            trans(
                "admin::app.marketing.communications.templates.delete-failed",
                &[("name", "admin::app.marketing.communications.templates.email-template")],
            ),
        )),
    }
}
