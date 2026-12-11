//! Sections that independent packages add to admin screens, without copies of core screens.
//!
//! A screen exposes *mount points*, each with a stable name and a typed context. A package
//! registers a [`SectionProvider`] at a mount point from its service provider's `register`:
//!
//! ```no_run
//! use rusty_register::admin_ui::sections::{self, OrderContext, Panel, Section, SectionFuture, SectionProvider};
//!
//! struct PaymentStatus;
//!
//! impl SectionProvider<OrderContext> for PaymentStatus {
//!     fn id(&self) -> &str {
//!         "acme-pay.status"
//!     }
//!
//!     fn permission(&self) -> Option<&str> {
//!         Some("sales.orders.view")
//!     }
//!
//!     fn resolve<'a>(&'a self, context: &'a OrderContext) -> SectionFuture<'a> {
//!         Box::pin(async move {
//!             if context.order.payment_method.as_deref() != Some("acme_pay") {
//!                 return Ok(None);
//!             }
//!             Ok(Some(Section::panel(Panel::new("Acme Pay").text("Reference", "AP-1"))))
//!         })
//!     }
//! }
//!
//! # fn register(app: &laravel::container::Registrar) {
//! sections::register(app, sections::ORDER_DETAILS_PAYMENT, PaymentStatus);
//! # }
//! ```
//!
//! When the screen renders, the core resolves the mount point's sections for the current record
//! and admin and passes them to the page as the `sections` prop:
//!
//! - A section whose [`permission`](SectionProvider::permission) the admin lacks is skipped
//!   before it resolves, so its data never reaches the page.
//! - A section that resolves to `None` (another payment method, a missing record) is skipped.
//! - The rest render in a deterministic order: by [`order`](SectionProvider::order), then by id.
//! - Two sections with the same id at one mount point are a programming error: registering the
//!   second panics at boot, naming the id and the mount point, rather than one silently hiding
//!   the other.
//!
//! A section is either a declarative [`Panel`] (fields, status, links, actions), which the core
//! renders with its own components and theme from the production bundle, or a
//! [`Section::component`]: the key of a Vue component the shop registered in its extensions
//! bundle, with the props to give it. Removing the package removes its registration, and with it
//! the section.

use std::any::Any;
use std::collections::HashMap;
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::{Arc, PoisonError, RwLock};

use laravel::container::Registrar;
use serde::Serialize;

/// A typed mount point: its stable name, and the context its sections receive.
pub struct MountPoint<C: 'static> {
    name: &'static str,
    context: PhantomData<fn(&C)>,
}

impl<C: 'static> MountPoint<C> {
    /// A mount point named `name`. A screen declares its mount points as constants.
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            context: PhantomData,
        }
    }

    /// The mount point's stable name, as pages and documentation refer to it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }
}

impl<C> Clone for MountPoint<C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C> Copy for MountPoint<C> {}

/// The payment block of the order detail screen (`admin.sales.orders.view`), beside the
/// order's payment and shipping information.
pub const ORDER_DETAILS_PAYMENT: MountPoint<OrderContext> = MountPoint::new("admin.order.details.payment");

/// Independent editors shown after the catalog product form.
pub const PRODUCT_EDIT_DETAILS: MountPoint<ProductContext> = MountPoint::new("admin.product.edit.details");

#[derive(Debug, Clone, Serialize)]
pub struct ProductContext {
    pub product_id: u32,
    pub admin: AdminSummary,
}

/// Every mount point the core screens expose.
pub const MOUNT_POINTS: &[&str] = &[ORDER_DETAILS_PAYMENT.name, PRODUCT_EDIT_DETAILS.name];

/// What an order screen's sections receive: the order shown and the admin viewing it.
#[derive(Debug, Clone, Serialize)]
pub struct OrderContext {
    pub order: OrderSummary,
    pub admin: AdminSummary,
}

/// The order a section is resolved for. A section that needs more loads it itself, by
/// [`id`](Self::id), in [`SectionProvider::resolve`].
#[derive(Debug, Clone, Serialize)]
pub struct OrderSummary {
    pub id: u32,
    pub increment_id: String,
    pub status: String,
    /// The order payment's method code, such as `cashondelivery` or `moneytransfer`.
    pub payment_method: Option<String>,
    pub channel_id: Option<u32>,
    pub customer_email: Option<String>,
    pub grand_total: f64,
    pub base_grand_total: f64,
    pub order_currency_code: Option<String>,
    pub base_currency_code: Option<String>,
}

/// The admin a section is resolved for.
#[derive(Debug, Clone, Serialize)]
pub struct AdminSummary {
    pub id: u32,
    pub name: String,
    /// `None` when the admin's role grants every permission.
    #[serde(skip)]
    pub permissions: Option<Vec<String>>,
}

impl AdminSummary {
    /// Whether the admin's role grants the ACL permission `key` (such as `sales.orders.view`).
    #[must_use]
    pub fn can(&self, key: &str) -> bool {
        self.permissions
            .as_ref()
            .is_none_or(|keys| keys.iter().any(|granted| granted == key))
    }
}

/// The future [`SectionProvider::resolve`] returns.
pub type SectionFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<Option<Section>>> + Send + 'a>>;

/// A section a package adds at a mount point.
pub trait SectionProvider<C>: Send + Sync + 'static {
    /// The section's id: stable, unique at its mount point, and namespaced by the package
    /// (`acme-pay.status`). Pages render sections keyed by it.
    fn id(&self) -> &str;

    /// Where the section renders among the mount point's sections: lower first, then by id.
    fn order(&self) -> i32 {
        0
    }

    /// The ACL permission the admin needs to see the section (`sales.orders.view`), checked
    /// before [`resolve`](Self::resolve) runs. `None` shows it to every admin who can open the
    /// screen.
    fn permission(&self) -> Option<&str> {
        None
    }

    /// The section for this context, or `None` when it doesn't apply (another payment method).
    /// Load only what the section shows: everything in the returned section reaches the page.
    fn resolve<'a>(&'a self, context: &'a C) -> SectionFuture<'a>;
}

/// A resolved section.
#[derive(Debug, Clone, Serialize)]
pub struct Section {
    #[serde(flatten)]
    body: Body,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Body {
    Panel {
        panel: Panel,
    },
    Component {
        component: String,
        props: serde_json::Value,
    },
}

impl Section {
    /// A declarative section, rendered by the core with its own components and theme.
    #[must_use]
    pub fn panel(panel: Panel) -> Self {
        Self {
            body: Body::Panel { panel },
        }
    }

    /// A section rendered by the Vue component the shop registered under `key` in its
    /// extensions bundle, with `props`. Without that registration, the page shows a readable
    /// notice in the section's place and the rest of the screen works as usual.
    ///
    /// # Panics
    ///
    /// When `props` doesn't serialize to a JSON object.
    #[must_use]
    pub fn component(key: impl Into<String>, props: impl Serialize) -> Self {
        let props = serde_json::to_value(props).expect("section props serialize");
        assert!(
            props.is_object() || props.is_null(),
            "section props must be a JSON object"
        );
        Self {
            body: Body::Component {
                component: key.into(),
                props,
            },
        }
    }
}

/// How a status, a badge or an action is coloured: one of the theme's status colours.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    #[default]
    Neutral,
    Success,
    Warning,
    Danger,
    Info,
}

/// A declarative section: a titled panel of labelled values, a status, links and actions.
/// Every string is shown as text, never as markup.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Panel {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    pub fields: Vec<Field>,
    pub links: Vec<Link>,
    pub actions: Vec<Action>,
}

/// The panel's status badge.
#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub label: String,
    pub tone: Tone,
}

/// A labelled value.
#[derive(Debug, Clone, Serialize)]
pub struct Field {
    pub label: String,
    #[serde(flatten)]
    pub value: FieldValue,
}

/// A field's value, which decides how the core formats it.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FieldValue {
    Text {
        value: String,
    },
    /// An amount in a currency (ISO 4217 code), formatted in the admin's locale.
    Money {
        amount: f64,
        currency: String,
    },
    /// An ISO 8601 date or date-time, formatted in the admin's locale.
    Date {
        value: String,
    },
    /// A short status, such as `Captured`.
    Badge {
        value: String,
        tone: Tone,
    },
    /// A value that links somewhere, such as a transaction id to the provider's dashboard.
    Link {
        value: String,
        url: String,
    },
}

/// A link under the panel.
#[derive(Debug, Clone, Serialize)]
pub struct Link {
    pub label: String,
    pub url: String,
}

/// The HTTP method of an [`Action`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Method {
    Post,
    Put,
    Delete,
}

/// A button that sends a request to the package's own route, with the panel's CSRF token, and
/// reloads the screen. The route's handler checks the admin's permission and the record itself.
#[derive(Debug, Clone, Serialize)]
pub struct Action {
    pub id: String,
    pub label: String,
    pub url: String,
    pub method: Method,
    /// A confirmation the admin accepts before the request is sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<String>,
    pub tone: Tone,
}

impl Panel {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn status(mut self, label: impl Into<String>, tone: Tone) -> Self {
        self.status = Some(Status {
            label: label.into(),
            tone,
        });
        self
    }

    #[must_use]
    pub fn field(mut self, label: impl Into<String>, value: FieldValue) -> Self {
        self.fields.push(Field {
            label: label.into(),
            value,
        });
        self
    }

    #[must_use]
    pub fn text(self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.field(label, FieldValue::Text { value: value.into() })
    }

    #[must_use]
    pub fn money(self, label: impl Into<String>, amount: f64, currency: impl Into<String>) -> Self {
        self.field(
            label,
            FieldValue::Money {
                amount,
                currency: currency.into(),
            },
        )
    }

    #[must_use]
    pub fn date(self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.field(label, FieldValue::Date { value: value.into() })
    }

    #[must_use]
    pub fn badge(self, label: impl Into<String>, badge: impl Into<String>, tone: Tone) -> Self {
        self.field(
            label,
            FieldValue::Badge {
                value: badge.into(),
                tone,
            },
        )
    }

    /// A field whose value links to `url`.
    #[must_use]
    pub fn linked(self, label: impl Into<String>, value: impl Into<String>, url: impl Into<String>) -> Self {
        self.field(
            label,
            FieldValue::Link {
                value: value.into(),
                url: url.into(),
            },
        )
    }

    /// A link under the panel's fields.
    #[must_use]
    pub fn link(mut self, label: impl Into<String>, url: impl Into<String>) -> Self {
        self.links.push(Link {
            label: label.into(),
            url: url.into(),
        });
        self
    }

    #[must_use]
    pub fn action(mut self, action: Action) -> Self {
        self.actions.push(action);
        self
    }
}

impl Action {
    /// A `POST` to `url`.
    #[must_use]
    pub fn post(id: impl Into<String>, label: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            url: url.into(),
            method: Method::Post,
            confirm: None,
            tone: Tone::Neutral,
        }
    }

    #[must_use]
    pub fn method(mut self, method: Method) -> Self {
        self.method = method;
        self
    }

    #[must_use]
    pub fn confirm(mut self, message: impl Into<String>) -> Self {
        self.confirm = Some(message.into());
        self
    }

    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// A section as the page receives it.
#[derive(Debug, Clone, Serialize)]
pub struct Resolved {
    pub id: String,
    pub mount: &'static str,
    #[serde(flatten)]
    pub section: Section,
}

struct Registered {
    id: String,
    order: i32,
    /// An `Arc<dyn SectionProvider<C>>` for the mount point's context type.
    provider: Box<dyn Any + Send + Sync>,
}

/// The registry, kept in the application's `config` by the core's service provider.
#[derive(Default)]
pub struct Sections {
    mounts: RwLock<HashMap<&'static str, Vec<Registered>>>,
}

impl std::fmt::Debug for Sections {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mounts = self.mounts.read().unwrap_or_else(PoisonError::into_inner);
        let ids: HashMap<_, Vec<_>> = mounts
            .iter()
            .map(|(mount, sections)| (*mount, sections.iter().map(|s| s.id.clone()).collect()))
            .collect();
        f.debug_struct("Sections").field("mounts", &ids).finish()
    }
}

impl Sections {
    /// Adds a provider at a mount point.
    ///
    /// # Panics
    ///
    /// When a section with the same id is already registered at the mount point.
    pub fn add<C: 'static>(&self, mount: MountPoint<C>, provider: impl SectionProvider<C>) {
        let id = provider.id().to_owned();
        assert!(
            !id.is_empty(),
            "an admin section needs a non-empty id (mount point `{}`)",
            mount.name
        );
        let order = provider.order();
        let provider: Arc<dyn SectionProvider<C>> = Arc::new(provider);
        let mut mounts = self.mounts.write().unwrap_or_else(PoisonError::into_inner);
        let sections = mounts.entry(mount.name).or_default();
        assert!(
            !sections.iter().any(|section| section.id == id),
            "the admin section `{id}` is registered twice at the mount point `{}`: section ids must be unique per \
             mount point, so rename one of them",
            mount.name
        );
        sections.push(Registered {
            id,
            order,
            provider: Box::new(provider),
        });
        sections.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
    }

    /// The ids registered at a mount point, in render order.
    pub fn ids(&self, mount: &str) -> Vec<String> {
        let mounts = self.mounts.read().unwrap_or_else(PoisonError::into_inner);
        mounts
            .get(mount)
            .map(|sections| sections.iter().map(|section| section.id.clone()).collect())
            .unwrap_or_default()
    }

    fn providers<C: 'static>(&self, mount: MountPoint<C>) -> Vec<(String, Arc<dyn SectionProvider<C>>)> {
        let mounts = self.mounts.read().unwrap_or_else(PoisonError::into_inner);
        mounts
            .get(mount.name)
            .into_iter()
            .flatten()
            .filter_map(|section| {
                section
                    .provider
                    .downcast_ref::<Arc<dyn SectionProvider<C>>>()
                    .map(|provider| (section.id.clone(), Arc::clone(provider)))
            })
            .collect()
    }
}

/// Registers a section provider at a mount point. Call it from a service provider's `register`.
///
/// # Panics
///
/// When the core's service provider isn't registered, or a section with the same id is already
/// registered at the mount point.
pub fn register<C: 'static>(app: &Registrar, mount: MountPoint<C>, provider: impl SectionProvider<C>) {
    app.config()
        .get::<Sections>()
        .expect("RustyRegisterServiceProvider sets up the admin sections")
        .add(mount, provider);
}

/// The ids registered at a mount point in the current application, in render order.
#[must_use]
pub fn registered(mount: &str) -> Vec<String> {
    laravel::config()
        .get::<Sections>()
        .map(|sections| sections.ids(mount))
        .unwrap_or_default()
}

/// The sections of a mount point for `context`, for the page's `sections` prop: those whose
/// permission `can` grants and that resolve to a section, in render order.
///
/// # Errors
///
/// When a provider fails to resolve.
pub async fn resolve<C: 'static>(
    mount: MountPoint<C>,
    context: &C,
    can: impl Fn(&str) -> bool,
) -> laravel::Result<Vec<Resolved>> {
    let providers = {
        let config = laravel::config();
        let Some(sections) = config.get::<Sections>() else {
            return Ok(Vec::new());
        };
        sections.providers(mount)
    };
    let mut resolved = Vec::new();
    for (id, provider) in providers {
        if provider.permission().is_some_and(|permission| !can(permission)) {
            continue;
        }
        if let Some(section) = provider.resolve(context).await? {
            resolved.push(Resolved {
                id,
                mount: mount.name,
                section,
            });
        }
    }
    Ok(resolved)
}
