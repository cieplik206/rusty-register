//! Port of `packages/Webkul/SocialLogin/src/Repositories/CustomerSocialAccountRepository.php`.

use laravel::db::{self, col};
use laravel::model::create;
use regex::Regex;

use super::SocialUser;
use crate::models::customer::{Customer, CustomerGroup};
use crate::models::social_login::CustomerSocialAccount;
use crate::support::core::{self, config};

/// Port of `CustomerSocialAccountRepository::findOrCreateCustomer`: the customer of the current
/// channel linked to the identity, else a new customer linked to it; `None` when the linked
/// customer belongs to another channel or the identity's email is already a customer's.
pub async fn find_or_create_customer(provider_user: &SocialUser, provider: &str) -> laravel::Result<Option<Customer>> {
    let core = core::load().await?;

    let channel_id = core
        .current_channel()
        .map(|channel| channel.id)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;

    let account = CustomerSocialAccount::query()
        .filter(CustomerSocialAccount::provider_name.eq(Some(provider.to_owned())))
        .filter(CustomerSocialAccount::provider_id.eq(Some(provider_user.id.clone())))
        .first()
        .await?;

    if let Some(account) = account {
        let customer = Customer::find(account.customer_id).await?;

        return Ok(customer.filter(|customer| belongs_to_channel(customer, channel_id)));
    }

    let email = Some(provider_user.email.clone()).filter(|email| !email.is_empty());

    if let Some(email) = &email
        && email_is_taken(email, channel_id).await?
    {
        return Ok(None);
    }

    let (first_name, last_name) = first_last_name(&provider_user.name);

    let verification = config::is_truthy(&core.config_data("customer.settings.email.verification"));

    let group = CustomerGroup::query()
        .filter(CustomerGroup::code.eq("general"))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("The general customer group is missing."))?;

    let customer = create!(Customer {
        email: email,
        first_name: first_name,
        last_name: last_name,
        status: 1,
        is_verified: !verification,
        channel_id: Some(channel_id),
        customer_group_id: Some(group.id),
    })
    .await?;

    create!(CustomerSocialAccount {
        customer_id: customer.id,
        provider_id: Some(provider_user.id.clone()),
        provider_name: Some(provider.to_owned()),
    })
    .await?;

    Ok(Some(customer))
}

/// Port of `CustomerSocialAccountRepository::getFirstLastName`: the last word of the name is the
/// last name, the rest the first name.
pub fn first_last_name(name: &str) -> (String, String) {
    let name = name.trim();

    let last_name = if name.contains(' ') {
        // `preg_replace('#.*\s([\w-]*)$#', '$1', $name)`: the ASCII word after the last
        // whitespace, else (no match) the name itself.
        let last_word = name
            .rfind(|character: char| character.is_ascii_whitespace())
            .map(|index| &name[index + 1..])
            .filter(|word| {
                word.bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
            });

        last_word.unwrap_or(name).to_owned()
    } else {
        String::new()
    };

    // `preg_replace('#'.$lastName.'#', '', $name)`: the last name is used as a pattern, which
    // fails (leaving nothing) when it isn't a valid one.
    let first_name = match Regex::new(&last_name) {
        Ok(pattern) => pattern.replace_all(name, "").trim().to_owned(),
        Err(_) => String::new(),
    };

    (first_name, last_name)
}

/// Port of `CustomerSocialAccountRepository::belongsToChannel`.
fn belongs_to_channel(customer: &Customer, channel_id: u32) -> bool {
    customer
        .channel_id
        .is_none_or(|customer_channel_id| customer_channel_id == channel_id)
}

/// Port of `CustomerSocialAccountRepository::emailIsTaken`: a customer of the channel, or of no
/// channel, already has the email.
async fn email_is_taken(email: &str, channel_id: u32) -> laravel::Result<bool> {
    Customer::query()
        .filter(Customer::email.eq(Some(email.to_owned())))
        .filter(db::any([col("channel_id").eq(channel_id), col("channel_id").is_null()]))
        .exists()
        .await
}
