//! Port of `packages/Webkul/Marketing/src/Helpers/Campaign.php` and `Mail/NewsletterMail.php`:
//! the campaigns `campaign:process` emails each day.

use laravel::db::{self, col};
use laravel::mail::{self, Address, Mailable, Message};

use crate::models::core::SubscribersList;
use crate::models::customer::{Customer, CustomerGroup};
use crate::models::marketing::{Campaign, Event, Template};
use crate::support::{core, php};

/// Port of `Webkul\Marketing\Mail\NewsletterMail`: the campaign's template, sent to one address
/// from the store's sender (`Webkul\Marketing\Mail\Mailable::buildFrom`).
pub struct NewsletterMail {
    pub email: String,
    pub subject: String,
    pub content: String,
}

impl Mailable for NewsletterMail {
    fn build(&self) -> laravel::Result<Message> {
        let message = Message::new()
            .to(self.email.as_str())
            .subject(self.subject.as_str())
            .html(self.content.as_str());

        Ok(match core::try_current() {
            Some(core) => {
                let sender = core.sender_email_details();

                message.from(Address::new(sender.email).with_name(sender.name))
            }
            None => message,
        })
    }
}

/// PHP's error reading a property of a missing relation (`$campaign->event->name`).
fn missing(relation: &str) -> laravel::Error {
    laravel::Error::msg(format!(
        "Attempt to read property on null: the campaign has no {relation}"
    ))
}

/// Port of `Campaign::process`: each active campaign whose template is active and whose event is
/// today (or that has none) emails its audience.
pub async fn process() -> laravel::Result<()> {
    let today = php::date("Y-m-d", &php::now());

    let campaign_ids: Vec<u32> = db::table("marketing_campaigns")
        .left_join(
            "marketing_events",
            col("marketing_campaigns.marketing_event_id").eq(col("marketing_events.id")),
        )
        .left_join(
            "marketing_templates",
            col("marketing_campaigns.marketing_template_id").eq(col("marketing_templates.id")),
        )
        .filter(col("marketing_campaigns.status").eq(true))
        .filter(col("marketing_templates.status").eq("active"))
        .filter(col("marketing_events.date").eq(today.as_str()) | col("marketing_events.date").is_null())
        .order_by("marketing_campaigns.id")
        .pluck("marketing_campaigns.id")
        .await?;

    for id in campaign_ids {
        let campaign = Campaign::find_or_fail(id).await?;

        let event = match campaign.marketing_event_id {
            Some(event_id) => Event::find(event_id).await?,
            None => None,
        }
        .ok_or_else(|| missing("event"))?;

        let emails = if event.name == "Birthday" {
            birthday_emails(&campaign).await?
        } else {
            email_addresses(&campaign).await?
        };

        let template = match campaign.marketing_template_id {
            Some(template_id) => Template::find(template_id).await?,
            None => None,
        }
        .ok_or_else(|| missing("email template"))?;

        for email in emails {
            mail::queue(NewsletterMail {
                email,
                subject: campaign.subject.clone(),
                content: template.content.clone(),
            })
            .await?;
        }
    }

    Ok(())
}

/// `$campaign->customer_group`.
async fn customer_group(campaign: &Campaign) -> laravel::Result<CustomerGroup> {
    match campaign.customer_group_id {
        Some(id) => CustomerGroup::find(id).await?,
        None => None,
    }
    .ok_or_else(|| missing("customer group"))
}

/// Port of `Campaign::getEmailAddresses`: the guests subscribed to the newsletter, or the
/// group's subscribed customers, each address once.
pub async fn email_addresses(campaign: &Campaign) -> laravel::Result<Vec<String>> {
    let group = customer_group(campaign).await?;

    let emails: Vec<String> = if group.code == "guest" {
        SubscribersList::query()
            .filter(SubscribersList::customer_id.is_null())
            .order_by(SubscribersList::id.asc())
            .get()
            .await?
            .into_iter()
            .map(|subscriber| subscriber.email)
            .collect()
    } else {
        Customer::query()
            .filter(Customer::customer_group_id.eq(group.id))
            .filter(Customer::subscribed_to_news_letter.eq(true))
            .order_by(Customer::id.asc())
            .get()
            .await?
            .into_iter()
            .filter_map(|customer| customer.email)
            .collect()
    };

    // `array_unique`: the first of each address, in order.
    let mut unique = Vec::new();
    for email in emails {
        if !unique.contains(&email) {
            unique.push(email);
        }
    }

    Ok(unique)
}

/// Port of `Campaign::getBirthdayEmails`: the group's subscribed customers born on today's month
/// and day.
pub async fn birthday_emails(campaign: &Campaign) -> laravel::Result<Vec<String>> {
    let group = customer_group(campaign).await?;

    let today = php::date("m-d", &php::now());

    // `db_grammar()->monthDay('date_of_birth')`.
    let born_today = db::raw!("TO_CHAR(date_of_birth, 'MM-DD') = {today}");

    let emails: Vec<Option<String>> = db::table("customers")
        .filter(col("customer_group_id").eq(group.id))
        .filter(born_today)
        .filter(col("subscribed_to_news_letter").eq(true))
        .order_by("id")
        .pluck("email")
        .await?;

    Ok(emails.into_iter().flatten().collect())
}
