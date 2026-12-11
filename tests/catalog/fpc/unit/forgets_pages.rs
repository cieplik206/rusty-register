//! Port of `packages/Webkul/FPC/tests/Unit/ForgetsPagesTest.php`.
//!
//! The PHP test exposes the `ForgetsPages` trait through an anonymous class; its functions are
//! public in `app::fpc::forgets_pages`.

use app::fpc::forgets_pages;
use app::models::core::Channel;
use laravel::testing::prelude::*;

use crate::support::fpc::FpcBench;
use crate::support::product::default_channel;

/// `beforeEach`: the page cache isolated for the test.
fn bench() -> FpcBench {
    let bench = FpcBench::new();
    bench.use_isolated_page_cache();
    bench
}

// Paths And Scopes

#[laravel::test]
async fn should_name_the_home_page_as_the_path_every_listing_change_has_to_drop(_app: Application) {
    let _bench = bench();

    assert_eq!(forgets_pages::home_path(), "/");
}

#[laravel::test]
async fn should_build_a_cache_scope_for_every_locale_and_currency_combination_of_a_channel(
    _app: Application,
) -> laravel::Result<()> {
    let mut bench = bench();
    let second_scope = bench.add_second_scope().await?;

    let channel = Channel::query().find_or_fail(default_channel().await?.id).await?;
    let scopes = forgets_pages::channel_scopes(&channel).await?;

    assert!(scopes.contains(&bench.current_scope().await?), "{scopes:?}");
    assert!(scopes.contains(&second_scope), "{scopes:?}");

    Ok(())
}

// Forgetting Pages

#[laravel::test]
async fn should_forget_a_path_in_every_scope_not_only_the_one_the_admin_is_browsing(
    _app: Application,
) -> laravel::Result<()> {
    let mut bench = bench();
    let second_scope = bench.add_second_scope().await?;

    let browsed = bench.cache_page("/summer-sale", None, None).await?;

    let other = bench.cache_page("/summer-sale", Some(&second_scope), None).await?;

    forgets_pages::forget_pages(&[Some("/summer-sale")]).await?;

    bench.assert_page_not_cached(&browsed, "").await?;

    bench
        .assert_page_not_cached(&other, "A page cached under a second locale or currency survived.")
        .await
}

#[laravel::test]
async fn should_forget_a_path_on_the_host_of_a_channel_served_on_its_own_domain(
    _app: Application,
) -> laravel::Result<()> {
    let bench = bench();
    let other_host_scope = bench.add_channel_on_host("shop-two.test").await?;

    let on_other_host = bench
        .cache_page("/summer-sale", Some(&other_host_scope), Some("shop-two.test"))
        .await?;

    let on_this_host = bench.cache_page("/summer-sale", Some(&other_host_scope), None).await?;

    forgets_pages::forget_pages(&[Some("/summer-sale")]).await?;

    bench
        .assert_page_not_cached(
            &on_other_host,
            "A channel on its own domain kept the page, since the host is part of the key.",
        )
        .await?;

    bench.assert_page_not_cached(&on_this_host, "").await
}

#[laravel::test]
async fn should_leave_pages_under_other_paths_alone(_app: Application) -> laravel::Result<()> {
    let bench = bench();
    let target = bench.cache_page("/summer-sale", None, None).await?;

    let bystander = bench.cache_page("/winter-sale", None, None).await?;

    forgets_pages::forget_pages(&[Some("/summer-sale")]).await?;

    bench.assert_page_not_cached(&target, "").await?;

    bench.assert_page_cached(&bystander, "").await
}

#[laravel::test]
async fn should_drop_empty_entries_and_still_forget_the_real_ones(_app: Application) -> laravel::Result<()> {
    let bench = bench();
    let target = bench.cache_page("/summer-sale", None, None).await?;

    forgets_pages::forget_pages(&[Some("/summer-sale"), None, Some(""), Some("/summer-sale")]).await?;

    bench.assert_page_not_cached(&target, "").await
}

#[laravel::test]
async fn should_touch_nothing_when_there_is_no_path_to_forget(_app: Application) -> laravel::Result<()> {
    let bench = bench();
    let bystander = bench.cache_page("/summer-sale", None, None).await?;

    forgets_pages::forget_pages(&[]).await?;

    forgets_pages::forget_pages(&[None, Some("")]).await?;

    bench.assert_page_cached(&bystander, "").await
}
