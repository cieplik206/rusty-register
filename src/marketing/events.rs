//! The events URL rewrites are announced with (`marketing.search_seo.url_rewrites.*`), which the
//! page cache listens to.

use laravel::event::Event;

use crate::models::marketing::URLRewrite;

/// `marketing.search_seo.url_rewrites.update.after`: a URL rewrite was saved.
#[derive(Event)]
pub struct URLRewriteUpdated {
    pub url_rewrite: URLRewrite,
}

/// `marketing.search_seo.url_rewrites.delete.before`: a URL rewrite is about to be deleted.
#[derive(Event)]
pub struct URLRewriteDeleting {
    pub url_rewrite_id: u32,
}

/// `marketing.search_seo.url_rewrites.create.before`: a URL rewrite is about to be created.
#[derive(Event)]
pub struct URLRewriteCreating;

/// `marketing.search_seo.url_rewrites.create.after`: a URL rewrite was created.
#[derive(Event)]
pub struct URLRewriteCreated {
    pub url_rewrite: URLRewrite,
}

/// `marketing.search_seo.url_rewrites.update.before`: a URL rewrite is about to be updated.
#[derive(Event)]
pub struct URLRewriteUpdating {
    pub url_rewrite_id: u32,
}

/// `marketing.search_seo.url_rewrites.delete.after`: a URL rewrite was deleted.
#[derive(Event)]
pub struct URLRewriteDeleted {
    pub url_rewrite_id: u32,
}
