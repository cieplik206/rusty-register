//! Bagisto's `Webkul\Marketing` package: email campaigns, URL rewrites and the search terms and
//! synonyms the storefront records, beyond their models.

pub mod campaigns;
pub mod events;
pub mod listeners;
pub mod search_synonyms;
pub mod search_terms;

use laravel::db::{self, col};
use serde_json::Value;

use crate::models::marketing::URLRewrite;
use crate::support::core::repositories::{create_row, delete_row, update_row};
use events::{URLRewriteCreated, URLRewriteCreating, URLRewriteDeleted, URLRewriteDeleting};

/// A Prettus repository of the package that only creates, updates and deletes its model's rows.
pub struct Repository {
    /// The repository's PHP class, which its cache and events are keyed by.
    pub class: &'static str,
    pub table: &'static str,
    /// The model's `$fillable`.
    pub fillable: &'static [&'static str],
}

impl Repository {
    /// `create($data)`: the new row's id.
    pub async fn create(&self, data: &Value) -> laravel::Result<u32> {
        let id = create_row(self.class, self.table, self.fillable, data).await?;

        Ok(u32::try_from(id).unwrap_or_default())
    }

    /// `update($data, $id)`.
    pub async fn update(&self, data: &Value, id: u32) -> laravel::Result<()> {
        update_row(self.class, self.table, self.fillable, data, id.into()).await
    }

    /// `delete($id)`: a row that does not exist fails as `findOrFail` does.
    pub async fn delete(&self, id: u32) -> laravel::Result<()> {
        let exists = db::table(self.table).filter(col("id").eq(id)).exists().await?;

        if !exists {
            return Err(laravel::abort(404));
        }

        delete_row(self.class, self.table, id.into()).await
    }
}

/// `TemplateRepository`.
pub const TEMPLATES: Repository = Repository {
    class: "Webkul\\Marketing\\Repositories\\TemplateRepository",
    table: "marketing_templates",
    fillable: &["name", "status", "content"],
};

/// `EventRepository`.
pub const EVENTS: Repository = Repository {
    class: "Webkul\\Marketing\\Repositories\\EventRepository",
    table: "marketing_events",
    fillable: &["name", "description", "date"],
};

/// `CampaignRepository`.
pub const CAMPAIGNS: Repository = Repository {
    class: "Webkul\\Marketing\\Repositories\\CampaignRepository",
    table: "marketing_campaigns",
    fillable: &[
        "name",
        "subject",
        "status",
        "channel_id",
        "customer_group_id",
        "marketing_template_id",
        "spooling",
        "marketing_event_id",
    ],
};

/// `URLRewriteRepository`.
pub const URL_REWRITES: Repository = Repository {
    class: "Webkul\\Marketing\\Repositories\\URLRewriteRepository",
    table: "url_rewrites",
    fillable: &["entity_type", "request_path", "target_path", "redirect_type", "locale"],
};

/// `URLRewriteRepository::create($data)` between `marketing.search_seo.url_rewrites.create.*`.
pub async fn create_url_rewrite(data: &Value) -> laravel::Result<URLRewrite> {
    URLRewriteCreating.dispatch().await?;

    let id = URL_REWRITES.create(data).await?;
    let url_rewrite = URLRewrite::find_or_fail(id).await?;

    URLRewriteCreated {
        url_rewrite: url_rewrite.clone(),
    }
    .dispatch()
    .await?;

    Ok(url_rewrite)
}

/// `URLRewriteRepository::delete($id)` between `marketing.search_seo.url_rewrites.delete.*`.
pub async fn delete_url_rewrite(id: u32) -> laravel::Result<()> {
    URLRewriteDeleting { url_rewrite_id: id }.dispatch().await?;

    URL_REWRITES.delete(id).await?;

    URLRewriteDeleted { url_rewrite_id: id }.dispatch().await
}

/// `SearchTermRepository`.
pub const SEARCH_TERMS: Repository = Repository {
    class: "Webkul\\Marketing\\Repositories\\SearchTermRepository",
    table: "search_terms",
    fillable: &[
        "term",
        "results",
        "uses",
        "redirect_url",
        "display_in_suggested_terms",
        "locale",
        "channel_id",
    ],
};

/// `SearchSynonymRepository`.
pub const SEARCH_SYNONYMS: Repository = Repository {
    class: "Webkul\\Marketing\\Repositories\\SearchSynonymRepository",
    table: "search_synonyms",
    fillable: &["name", "terms"],
};
