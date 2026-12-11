//! Port of `packages/Webkul/Shop/tests/Feature/Customers/AccountOverviewTest.php`.

use app::models::core::{Direction, Locale};
use app::models::customer::Customer;
use app::support::routes::Param;
use app::support::translator::{trans, trans_in};
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;

use super::current_channel;
use crate::support::shop::Shopper;
use crate::support::{route, route_with};

/// `pageTitle($html)`: the text inside the page's title tag.
fn page_title(html: &str) -> String {
    html.split_once("<title>")
        .and_then(|(_, rest)| rest.split_once("</title>"))
        .map(|(title, _)| title.trim().to_owned())
        .unwrap_or_default()
}

/// `offerStorefrontLocale($code)`: offer a locale on the storefront, whatever the installation
/// seeded.
async fn offer_storefront_locale(code: &str) -> laravel::Result<()> {
    let locale = match Locale::query().filter(Locale::code.eq(code)).first().await? {
        Some(locale) => locale,
        None => {
            create!(Locale {
                code: code,
                name: code,
                direction: Direction::Ltr,
            })
            .await?
        }
    };

    let channel = current_channel().await?;

    let attached = db::table("channel_locales")
        .filter(col("channel_id").eq(channel.id))
        .filter(col("locale_id").eq(locale.id))
        .count()
        .await?;

    if attached == 0 {
        db::table("channel_locales")
            .insert(values! { channel_id: channel.id, locale_id: locale.id })
            .await?;
    }

    Ok(())
}

/// `beforeEach`: the shopper is signed in as a new customer.
async fn signed_in(app: &Application) -> laravel::Result<(Shopper, Customer)> {
    let shopper = Shopper::new(app);

    let customer = shopper.login_as_customer(None).await?;

    Ok((shopper, customer))
}

// Page Identity

#[laravel::test]
async fn should_title_the_account_overview_as_the_account_not_the_orders_page(app: Application) -> laravel::Result<()> {
    let (shopper, _customer) = signed_in(&app).await?;

    let response = shopper.send(shopper.get(route("shop.customers.account.index"))).await;
    response.assert_ok();

    let title = page_title(&response.text());

    assert_eq!(title, trans("shop::app.layouts.my-account", &[]));
    assert_ne!(title, trans("shop::app.customers.account.orders.title", &[]));
    Ok(())
}

// Account Menu

#[laravel::test]
async fn should_greet_the_customer_in_the_storefront_locale(app: Application) -> laravel::Result<()> {
    let (shopper, customer) = signed_in(&app).await?;

    offer_storefront_locale("de").await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.index",
            vec![Param::Named("locale".into(), "de".into())],
        )))
        .await
        .assert_ok()
        .assert_see_html(&trans_in(
            "shop::app.components.layouts.account.greeting",
            &[("name", &customer.first_name)],
            "de",
        ))
        .assert_dont_see_html(&format!("Hello! {}", customer.first_name));
    Ok(())
}

#[laravel::test]
async fn should_describe_the_profile_image_in_the_storefront_locale(app: Application) -> laravel::Result<()> {
    let (shopper, _customer) = signed_in(&app).await?;

    offer_storefront_locale("de").await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.index",
            vec![Param::Named("locale".into(), "de".into())],
        )))
        .await
        .assert_ok()
        .assert_see_html(&trans_in(
            "shop::app.components.layouts.account.profile-image",
            &[],
            "de",
        ))
        .assert_dont_see_html("alt=\"Profile Image\"");
    Ok(())
}
