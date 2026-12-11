//! Screens registered by the host or a package and rendered in the shared admin layout.
use super::sections::{AdminSummary, Resolved, Section};
use crate::support::{core::Core, routes};
use laravel::container::Registrar;
use laravel::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{PoisonError, RwLock};

pub type PageFuture = Pin<Box<dyn Future<Output = laravel::Result<Value>> + Send>>;
#[derive(Clone, Copy)]
pub struct Page {
    key: &'static str,
    title: &'static str,
    component: &'static str,
    permission: &'static str,
    icon: &'static str,
    props: Option<fn(AdminSummary) -> PageFuture>,
}
impl Page {
    pub const fn new(
        key: &'static str,
        title: &'static str,
        component: &'static str,
        permission: &'static str,
    ) -> Self {
        Self {
            key,
            title,
            component,
            permission,
            icon: "icon-cms",
            props: None,
        }
    }
    #[must_use]
    pub const fn with_props(mut self, props: fn(AdminSummary) -> PageFuture) -> Self {
        self.props = Some(props);
        self
    }
    #[must_use]
    pub const fn with_icon(mut self, icon: &'static str) -> Self {
        self.icon = icon;
        self
    }
}

#[derive(Default)]
pub(crate) struct Pages(RwLock<BTreeMap<&'static str, Page>>);

/// A key is one URL segment. Duplicate keys are a startup error.
pub fn register(app: &Registrar, page: Page) {
    assert!(
        !page.key.is_empty()
            && page
                .key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            && !page.permission.is_empty(),
        "An extension page needs a URL-safe key and an ACL permission"
    );
    let registry = app
        .config()
        .get::<Pages>()
        .expect("RustyRegisterServiceProvider sets up admin pages");
    assert!(
        registry
            .0
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(page.key, page)
            .is_none(),
        "Duplicate extension page key"
    );
}
pub(crate) fn menu(core: &Core) -> Vec<Value> {
    let Some(admin) = super::section_admin(core) else {
        return Vec::new();
    };
    let config = laravel::config();
    let Some(registry) = config.get::<Pages>() else {
        return Vec::new();
    };
    let entries = registry.0.read().unwrap_or_else(PoisonError::into_inner);
    entries.values().filter(|p|admin.can(p.permission)).filter_map(|p|{
        let path=routes::path("admin.extensions.show",vec![p.key.into()]).ok()?;
        let url=laravel::url::to(&path);
        Some(json!({"key":format!("extension.{}",p.key),"name":p.title,"url":url,"icon":p.icon,"active":core.request().path.trim_matches('/')==path.trim_matches('/'),"children":[]}))
    }).collect()
}
pub(crate) async fn show(Params(key): Params<String>) -> laravel::Result<Response> {
    let page = laravel::config()
        .get::<Pages>()
        .and_then(|r| {
            r.0.read()
                .unwrap_or_else(PoisonError::into_inner)
                .get(key.as_str())
                .copied()
        })
        .ok_or_else(|| laravel::abort(404))?;
    let admin = super::authorize(page.permission)?;
    let props = match page.props {
        Some(load) => load(admin).await?,
        None => json!({}),
    };
    let section = Resolved {
        id: page.key.to_owned(),
        mount: "admin.extension.page",
        section: Section::component(page.component, props),
    };
    Ok(super::page(
        "admin.extensions.show",
        json!({"title":page.title,"sections":[section]}),
    )
    .into_response())
}
