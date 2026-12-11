//! Port of `packages/Webkul/FPC/tests/Feature/SectionCacheInvalidationTest.php`.
//!
//! The PHP test of a layout section mocks the `ResponseCache` facade to expect one `clear()` and
//! no `selectCachedItems()`. Here the page cache is the isolated one, and the clear shows as a
//! page the section is not drawn on being dropped with every other page.

use app::fpc::listeners::section as listener;
use app::models::theme::Section;
use app::support::core::config;
use app::theme::section_types::{self, SectionType};
use laravel::model::create;
use laravel::testing::prelude::*;

use crate::support::fpc::FpcBench;

/// `Webkul\FPC\Tests\Fixtures\Sections\PromoBarSection`: a theme's own section type that the
/// layout draws on every page.
const PROMO_BAR_SECTION: &str = "Webkul\\FPC\\Tests\\Fixtures\\Sections\\PromoBarSection";

fn promo_bar_section() -> SectionType {
    SectionType {
        layout: true,
        ..SectionType::plain(PROMO_BAR_SECTION, "promo_bar")
    }
}

/// `it('should clear every page when a section the layout draws changes')`.
async fn assert_every_page_cleared(r#type: &str, theme_sections: Option<Vec<&str>>) -> laravel::Result<()> {
    if let Some(theme_sections) = theme_sections {
        section_types::register(PROMO_BAR_SECTION, promo_bar_section);
        config::set("themes.shop.default.customize.sections", json!(theme_sections));
    }

    let section = create!(Section::factory() {
        r#type: r#type,
        theme_code: "default",
    })
    .await?;

    let bench = FpcBench::new();
    bench.use_isolated_page_cache();
    let unrelated = bench.cache_page("/summer-sale", None, None).await?;

    listener::after_update(&section).await?;

    bench
        .assert_page_not_cached(&unrelated, "The response cache was not cleared.")
        .await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_clear_every_page_when_a_section_the_layout_draws_changes__dataset_footer_links(
    _app: Application,
) -> laravel::Result<()> {
    assert_every_page_cleared("footer_links", None).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_clear_every_page_when_a_section_the_layout_draws_changes__dataset_service_promises(
    _app: Application,
) -> laravel::Result<()> {
    assert_every_page_cleared("services_content", None).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_clear_every_page_when_a_section_the_layout_draws_changes__dataset_a_theme_own_layout_type(
    _app: Application,
) -> laravel::Result<()> {
    assert_every_page_cleared("promo_bar", Some(vec![PROMO_BAR_SECTION])).await
}

#[laravel::test]
async fn should_drop_the_home_page_in_every_locale_currency_and_channel_host_when_a_home_page_section_changes(
    _app: Application,
) -> laravel::Result<()> {
    let mut bench = FpcBench::new();
    bench.use_isolated_page_cache();

    let other_host_scope = bench.add_channel_on_host("shop-two.test").await?;

    let second_scope = bench.add_second_scope().await?;

    let section = create!(Section::factory() {
        r#type: "product_carousel",
        theme_code: "default",
    })
    .await?;

    let home = bench.cache_page("/", None, None).await?;

    let other_scope_home = bench.cache_page("/", Some(&second_scope), None).await?;

    let other_host_home = bench
        .cache_page("/", Some(&other_host_scope), Some("shop-two.test"))
        .await?;

    let bystander = bench.cache_page("/summer-sale", None, None).await?;

    listener::after_create(&section).await?;

    bench.assert_page_not_cached(&home, "").await?;

    bench
        .assert_page_not_cached(
            &other_scope_home,
            "The home page kept the old section in a second locale and currency.",
        )
        .await?;

    bench
        .assert_page_not_cached(
            &other_host_home,
            "The home page kept the old section on a channel served on its own domain.",
        )
        .await?;

    bench
        .assert_page_cached(&bystander, "A home page section emptied pages it is not drawn on.")
        .await
}
