//! The storefront's smaller pages: `PageController` (CMS pages), `CompareController` (the compare
//! page) and `SubscriptionController` (the newsletter).

use crate::support::views::composed as view;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::api::compare::comparable_attributes;
use super::input;
use crate::cms::pages;
use crate::customer::current_customer;
use crate::customer::events::{CustomerSubscribed, CustomerSubscribing};
use crate::http::validation::validate;
use crate::models::attribute::AttributeTranslation;
use crate::models::cms::{Page, PageTranslation};
use crate::models::core::SubscribersList;
use crate::models::customer::Customer;
use crate::models::marketing::URLRewrite;
use crate::shop::resources::translated;
use crate::support::core::{self, config::display};
use crate::support::translator::trans;
use crate::support::{routes, translator};

/// `shop.cms.page`: the page of the URL key on the current channel, else where a CMS URL rewrite
/// of the locale sends the request.
pub async fn cms_page(Params(url_key): Params<String>) -> laravel::Result<Response> {
    let core = core::load().await?;
    let channel_id = core.current_channel().map(|channel| channel.id).unwrap_or_default();

    let page = pages::find_by_url_key_in_channel(&url_key, channel_id).await?;

    let Some(page) = page else {
        let rewrite = URLRewrite::query()
            .filter(URLRewrite::entity_type.eq("cms_page"))
            .filter(URLRewrite::request_path.eq(url_key.as_str()))
            .filter(URLRewrite::locale.eq(translator::locale()))
            .first()
            .await?;

        return match rewrite {
            Some(rewrite) => {
                let status = rewrite
                    .redirect_type
                    .as_deref()
                    .and_then(|status| status.parse::<u16>().ok())
                    .unwrap_or(302);

                Ok(Redirect::to(laravel::url::to(&rewrite.target_path))
                    .status(status)
                    .into_response())
            }
            None => Err(laravel::abort(404)),
        };
    };

    Ok(view("shop.cms.page", json!({ "page": page_data(&page).await? })).into_response())
}

/// The page with its translated attributes in the current locale, else the fallback one.
async fn page_data(page: &Page) -> laravel::Result<Value> {
    let translations = PageTranslation::query()
        .filter(PageTranslation::cms_page_id.eq(page.id))
        .order_by(PageTranslation::id)
        .get()
        .await?;

    let mut data = serde_json::to_value(page)?;
    let field = |value_of: fn(&PageTranslation) -> Option<String>| {
        translated(&translations, |translation| translation.locale.as_str(), value_of)
    };

    data["page_title"] = json!(field(|translation| Some(translation.page_title.clone())));
    data["url_key"] = json!(field(|translation| Some(translation.url_key.clone())));
    data["html_content"] = json!(field(|translation| translation.html_content.clone()));
    data["meta_title"] = json!(field(|translation| translation.meta_title.clone()));
    data["meta_description"] = json!(field(|translation| translation.meta_description.clone()));
    data["meta_keywords"] = json!(field(|translation| translation.meta_keywords.clone()));

    Ok(data)
}

/// `shop.compare.index`: the compare page, with the attributes it compares on.
pub async fn compare() -> laravel::Result<Response> {
    let mut attributes = Vec::new();

    for comparable in comparable_attributes().await? {
        let translations = AttributeTranslation::query()
            .filter(AttributeTranslation::attribute_id.eq(comparable.attribute.id))
            .order_by(AttributeTranslation::id)
            .get()
            .await?;

        let mut attribute = serde_json::to_value(&comparable.attribute)?;
        attribute["name"] = json!(translated(
            &translations,
            |translation| translation.locale.as_str(),
            |translation| translation.name.clone(),
        ));
        attribute["options"] = json!(
            comparable
                .options
                .iter()
                .map(|(id, label)| json!({ "id": id, "attribute_id": comparable.attribute.id, "label": label }))
                .collect::<Vec<_>>()
        );

        attributes.push(attribute);
    }

    Ok(view("shop.compare.index", json!({ "comparableAttributes": attributes })).into_response())
}

/// `shop.subscription.store`: the email subscribed to the newsletter, unless it already is.
pub async fn subscribe(session: Session) -> laravel::Result<Response> {
    let input = input();

    validate(&input, &[("email", "required|max:255|email")]).await?;

    let email = display(&input["email"]);

    CustomerSubscribing.dispatch().await?;

    let already_subscribed = SubscribersList::query()
        .filter(SubscribersList::email.eq(email.as_str()))
        .filter(SubscribersList::is_subscribed.eq(true))
        .first()
        .await?
        .is_some();

    if already_subscribed {
        session.flash("error", trans("shop::app.subscription.already", &[]));

        return Ok(Redirect::back().into_response());
    }

    let customer = current_customer().await;

    let subscription = upsert_subscription(&email, customer.as_ref()).await?;

    if let Some(mut customer) = customer {
        update!(customer {
            subscribed_to_news_letter: true
        })
        .await?;
    }

    CustomerSubscribed { subscription }.dispatch().await?;

    session.flash("success", trans("shop::app.subscription.subscribe-success", &[]));

    Ok(Redirect::back().into_response())
}

/// `SubscriptionController::upsertSubscription`: the email's subscription turned on, its token
/// and customer filled in where missing, else a new one on the current channel.
async fn upsert_subscription(email: &str, customer: Option<&Customer>) -> laravel::Result<SubscribersList> {
    let token = laravel::str::random(64);

    let existing = SubscribersList::query()
        .filter(SubscribersList::email.eq(email))
        .first()
        .await?;

    if let Some(mut existing) = existing {
        let token = existing.token.clone().unwrap_or(token);
        let customer_id = match (existing.customer_id, customer) {
            (None, Some(customer)) if customer.email.as_deref() == Some(email) => Some(customer.id),
            (customer_id, _) => customer_id,
        };

        update!(existing {
            is_subscribed: true,
            token: Some(token),
            customer_id: customer_id,
        })
        .await?;

        return Ok(existing);
    }

    let channel_id = core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .unwrap_or_default();

    create!(SubscribersList {
        is_subscribed: true,
        token: Some(token),
        customer_id: customer.map(|customer| customer.id),
        email: email.to_owned(),
        channel_id: channel_id,
    })
    .await
}

/// `shop.subscription.destroy`: the subscriptions of the token removed.
pub async fn unsubscribe(session: Session, Params(token): Params<String>) -> laravel::Result<Response> {
    SubscribersList::query()
        .filter(SubscribersList::token.eq(Some(token)))
        .delete()
        .await?;

    session.flash("success", trans("shop::app.subscription.unsubscribe-success", &[]));

    Ok(routes::redirect("shop.home.index")?.into_response())
}
