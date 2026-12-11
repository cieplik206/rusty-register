//! `SocialLogin\CustomerSocialAccountTableSeeder`: enables every social login provider on the default channel.

use laravel::db::{self, values};

const PROVIDERS: [&str; 5] = ["facebook", "twitter", "google", "linkedin", "github"];

pub async fn seed() -> laravel::Result<()> {
    let now = laravel::now();

    let rows: Vec<_> = PROVIDERS
        .iter()
        .map(|provider| {
            values! {
                code: format!("customer.settings.social_login.enable_{provider}"),
                value: "1",
                channel_code: "default",
                locale_code: None::<&str>,
                created_at: &now,
                updated_at: &now,
            }
        })
        .collect();

    db::table("core_config").insert(rows).await?;

    Ok(())
}
