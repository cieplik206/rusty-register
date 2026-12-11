//! Port of `packages/Webkul/FPC/tests/Feature/PageCacheInvalidationTest.php`.

use app::cms::events::{PageDeleting, PageUpdated};
use app::fpc::PageRequest;
use app::models::cms::{Page, PageTranslation};
use laravel::model::create;
use laravel::testing::prelude::*;

use crate::support::fpc::FpcBench;

struct SetUp {
    bench: FpcBench,
    second_scope: String,
    page: Page,
    guest_page: PageRequest,
    other_scope_page: PageRequest,
    other_host_page: PageRequest,
    bystander: PageRequest,
}

/// `beforeEach`: a CMS page cached for a guest, in a second locale and currency, and on a channel
/// served on its own host, beside an unrelated page.
async fn set_up() -> laravel::Result<SetUp> {
    let mut bench = FpcBench::new();
    bench.use_isolated_page_cache();

    let other_host_scope = bench.add_channel_on_host("shop-two.test").await?;

    let second_scope = bench.add_second_scope().await?;

    let page = Page::factory().has_translations().create().await?;

    let url_key = PageTranslation::query()
        .filter(PageTranslation::cms_page_id.eq(page.id))
        .first()
        .await?
        .expect("the page has a translation")
        .url_key;
    let path = format!("/page/{url_key}");

    let guest_page = bench.cache_page(&path, None, None).await?;

    let other_scope_page = bench.cache_page(&path, Some(&second_scope), None).await?;

    let other_host_page = bench
        .cache_page(&path, Some(&other_host_scope), Some("shop-two.test"))
        .await?;

    let bystander = bench.cache_page("/page/some-other-page", None, None).await?;

    Ok(SetUp {
        bench,
        second_scope,
        page,
        guest_page,
        other_scope_page,
        other_host_page,
        bystander,
    })
}

// CMS Page Invalidation

#[laravel::test]
async fn should_drop_a_cms_page_in_every_locale_currency_and_channel_host_when_it_is_updated_and_nothing_else(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;
    let bench = &set_up.bench;

    PageUpdated {
        page: set_up.page.clone(),
    }
    .dispatch()
    .await?;

    bench.assert_page_not_cached(&set_up.guest_page, "").await?;

    bench
        .assert_page_not_cached(
            &set_up.other_scope_page,
            "A second locale and currency kept the page as it was before the edit.",
        )
        .await?;

    bench
        .assert_page_not_cached(
            &set_up.other_host_page,
            "A channel on its own domain kept the page as it was before the edit.",
        )
        .await?;

    bench
        .assert_page_cached(
            &set_up.bystander,
            "Editing one page emptied the cache of pages it has nothing to do with.",
        )
        .await
}

#[laravel::test]
async fn should_drop_a_cms_page_in_every_locale_currency_and_channel_host_when_it_is_deleted_and_nothing_else(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;
    let bench = &set_up.bench;

    PageDeleting {
        page_id: set_up.page.id,
    }
    .dispatch()
    .await?;

    bench.assert_page_not_cached(&set_up.guest_page, "").await?;

    bench
        .assert_page_not_cached(
            &set_up.other_scope_page,
            "A second locale and currency kept serving a deleted page.",
        )
        .await?;

    bench
        .assert_page_not_cached(
            &set_up.other_host_page,
            "A channel on its own domain kept serving a deleted page.",
        )
        .await?;

    bench.assert_page_cached(&set_up.bystander, "").await
}

#[laravel::test]
async fn should_drop_a_cms_page_under_the_url_key_of_each_of_its_translations(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;
    let bench = &set_up.bench;
    let second_locale = bench.second_locale.clone().expect("the second scope has a locale");

    create!(PageTranslation::factory() {
        cms_page_id: set_up.page.id,
        locale: second_locale.code,
        url_key: "about-us-translated",
    })
    .await?;

    let translated = bench
        .cache_page("/page/about-us-translated", Some(&set_up.second_scope), None)
        .await?;

    let page = Page::query().find_or_fail(set_up.page.id).await?;
    PageUpdated { page }.dispatch().await?;

    bench
        .assert_page_not_cached(
            &translated,
            "The page kept its old copy under the url key of another locale.",
        )
        .await
}
