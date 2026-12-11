//! Acme Notes, a test add-on: internal notes on an order, kept by a Vue form on the admin order
//! screen.
//!
//! The section at `admin.order.details.payment` is the Vue component registered under
//! [`COMPONENT`], with typed props ([`NotesProps`]). The component's source ships in this crate's
//! `frontend/` directory; `rusty-register:publish` copies it to
//! `resources/js/vendor/acme-notes/`, and the shop registers it in its extensions entry:
//!
//! ```ts
//! import { registerSectionComponents } from '@rusty-register/admin'
//! import acmeNotes from './vendor/acme-notes'
//!
//! registerSectionComponents(acmeNotes)
//! ```
//!
//! then rebuilds its extensions (`npm run build:admin-extensions`). Until it does, the panel
//! shows a notice in the section's place and the rest of the order screen works as before.

use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::model::create;
use laravel::prelude::*;
use rusty_register::admin_ui::sections::{OrderContext, Section, SectionFuture, SectionProvider};
use rusty_register::admin_ui::{self, frontend, sections};
use rusty_register::models::sales::{Order, OrderComment};
use serde::Serialize;

/// The section's id at `admin.order.details.payment`.
pub const SECTION_ID: &str = "acme-notes.notes";

/// The key the shop registers the Vue component under.
pub const COMPONENT: &str = "acme-notes.order-notes";

/// The permission that shows the notes.
pub const VIEW_PERMISSION: &str = "sales.orders.view";

/// The permission that adds a note: the one that comments on orders.
pub const WRITE_PERMISSION: &str = "sales.orders.view";

/// What marks an order comment as one of this add-on's notes.
pub const MARKER: &str = "[acme-notes] ";

/// The longest note, in characters.
pub const MAX_LENGTH: usize = 200;

pub struct AcmeNotesServiceProvider;

impl ServiceProvider for AcmeNotesServiceProvider {
    fn register(&self, app: &mut Registrar) {
        sections::register(app, sections::ORDER_DETAILS_PAYMENT, NotesSection);
        frontend::register(app, "acme-notes", concat!(env!("CARGO_MANIFEST_DIR"), "/frontend"));
        admin_ui::admin_routes(app, |route| {
            route.post("/acme-notes/orders/{order}/notes", store);
        });
    }
}

/// The component's props.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotesProps {
    pub order_id: u32,
    pub increment_id: String,
    pub notes: Vec<Note>,
    /// Where the form posts; `None` when the admin may not add notes.
    pub store_url: Option<String>,
    pub max_length: usize,
}

#[derive(Debug, Serialize)]
pub struct Note {
    pub id: u32,
    pub text: String,
}

fn store_url(order: u32) -> String {
    let prefix = laravel::config()
        .section::<rusty_register::config::bagisto::Bagisto>()
        .admin_url
        .clone();
    let prefix = prefix.trim_matches('/');
    let path = if prefix.is_empty() {
        format!("/acme-notes/orders/{order}/notes")
    } else {
        format!("/{prefix}/acme-notes/orders/{order}/notes")
    };
    laravel::url::to(&path)
}

async fn notes(order: u32) -> laravel::Result<Vec<Note>> {
    let comments = OrderComment::query()
        .filter(OrderComment::order_id.eq(Some(order)))
        .order_by(OrderComment::id.asc())
        .get()
        .await?;
    Ok(comments
        .into_iter()
        .filter_map(|comment| {
            comment.comment.strip_prefix(MARKER).map(|text| Note {
                id: comment.id,
                text: text.to_owned(),
            })
        })
        .collect())
}

struct NotesSection;

impl SectionProvider<OrderContext> for NotesSection {
    fn id(&self) -> &str {
        SECTION_ID
    }

    fn order(&self) -> i32 {
        20
    }

    fn permission(&self) -> Option<&str> {
        Some(VIEW_PERMISSION)
    }

    fn resolve<'a>(&'a self, context: &'a OrderContext) -> SectionFuture<'a> {
        Box::pin(async move {
            let order = &context.order;
            Ok(Some(Section::component(
                COMPONENT,
                NotesProps {
                    order_id: order.id,
                    increment_id: order.increment_id.clone(),
                    notes: notes(order.id).await?,
                    store_url: context.admin.can(WRITE_PERMISSION).then(|| store_url(order.id)),
                    max_length: MAX_LENGTH,
                },
            )))
        })
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreNote {
    #[validate(required, max_length(200))]
    note: String,
}

/// `POST {admin}/acme-notes/orders/{order}/notes`: adds a note. It checks the admin's
/// permission and that the order exists itself; the form's field errors come back as the
/// `note` key of the page's errors.
async fn store(
    session: Session,
    Params(order): Params<u32>,
    Valid(form): Valid<StoreNote>,
) -> laravel::Result<Response> {
    admin_ui::authorize(WRITE_PERMISSION)?;
    let order = Order::find_or_fail(order).await?;

    create!(OrderComment {
        order_id: order.id,
        comment: format!("{MARKER}{}", form.note.trim()),
        customer_notified: false,
    })
    .await?;

    session.flash("success", "Acme Notes: note added.");
    Ok(Redirect::to(rusty_register::support::routes::url(
        "admin.sales.orders.view",
        vec![order.id.into()],
    )?)
    .into_response())
}
