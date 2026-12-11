//! Port of `packages/Webkul/FPC/tests/Feature/CustomerPageCacheTest.php`.

use app::models::cms::{Page, PageTranslation};
use app::models::customer::Customer;
use laravel::testing::prelude::*;

use crate::support::customer_session;
use crate::support::fpc::FpcBench;
use crate::support::product::default_channel;

/// `beforeEach`: the page cache isolated for the test, and the path of a CMS page of the current
/// channel.
async fn set_up() -> laravel::Result<(FpcBench, String)> {
    let bench = FpcBench::new();
    bench.use_isolated_page_cache();

    let page = Page::factory().has_translations().create().await?;

    page.channels().attach([default_channel().await?.id]).await?;

    let translation = PageTranslation::query()
        .filter(PageTranslation::cms_page_id.eq(page.id))
        .first()
        .await?
        .expect("the page has a translation");

    Ok((bench, format!("/page/{}", translation.url_key)))
}

// Guest And Customer Pages

#[laravel::test]
async fn should_store_a_storefront_page_for_a_guest(app: Application) -> laravel::Result<()> {
    let (bench, cms_path) = set_up().await?;

    app.get(&cms_path).await.assert_ok();

    let request = bench.page_request(&cms_path, None, None).await?;
    bench.assert_page_cached(&request, "").await
}

#[laravel::test]
async fn should_never_store_a_storefront_page_for_a_signed_in_customer(app: Application) -> laravel::Result<()> {
    let (bench, cms_path) = set_up().await?;

    let customer = Customer::factory().create().await?;

    app.get(&cms_path)
        .with_session(customer_session(customer.id))
        .await
        .assert_ok();

    let customer_scope = format!("{}{}", bench.current_scope().await?, customer.id);
    let request = bench.page_request(&cms_path, Some(&customer_scope), None).await?;
    bench.assert_page_not_cached(&request, "").await?;

    let request = bench.page_request(&cms_path, None, None).await?;
    bench.assert_page_not_cached(&request, "").await
}

#[laravel::test]
async fn should_never_serve_a_signed_in_customer_a_page_cached_for_them_before(
    app: Application,
) -> laravel::Result<()> {
    let (bench, cms_path) = set_up().await?;

    let customer = Customer::factory().create().await?;

    let customer_scope = format!("{}{}", bench.current_scope().await?, customer.id);
    bench.cache_page(&cms_path, Some(&customer_scope), None).await?;

    let response = app.get(&cms_path).with_session(customer_session(customer.id)).await;

    response.assert_ok();
    assert_ne!(response.text(), "cached");

    Ok(())
}
