//! `Webkul\Shop\Http\Controllers\Customer\Account\DownloadableProductController`: the links the
//! customer bought, and their downloads.

use crate::support::views::composed as view;
use laravel::http::Download;
use laravel::http::client;
use laravel::prelude::*;

use super::signed_in_customer;
use crate::http::handlers::admin::settings::datagrid;
use crate::models::sales::DownloadableLinkPurchased;
use crate::sales::downloadable_link_purchased::consume_download;
use crate::shop::data_grids::downloadable_products::DownloadableProductDataGrid;
use crate::shop::external_url::validate_external_url;
use crate::support::routes;
use crate::support::translator::trans;

const DISK: &str = "private";

/// `shop.customers.account.downloadable_products.index`.
pub async fn index(session: Session, request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        let customer = signed_in_customer(&session).await?;

        return datagrid(DownloadableProductDataGrid::data_grid(customer.id)).await;
    }

    Ok(view("shop.customers.account.downloadable-products.index", ()).into_response())
}

/// `isDeliverable($purchasedLink)`: its file is on the private disk, or its URL is a public one.
async fn is_deliverable(link: &DownloadableLinkPurchased) -> laravel::Result<bool> {
    if link.r#type == "file" {
        return laravel::storage::disk(DISK)?
            .exists(link.file.as_deref().unwrap_or_default())
            .await;
    }

    Ok(validate_external_url(link.url.as_deref().unwrap_or_default()).await)
}

/// `serveLink($purchasedLink)`.
async fn serve_link(link: &DownloadableLinkPurchased) -> laravel::Result<Response> {
    if link.r#type == "file" {
        return Ok(laravel::storage::disk(DISK)?
            .download(link.file.as_deref().unwrap_or_default())?
            .into_response());
    }

    let url = link.url.as_deref().unwrap_or_default();
    let file_name = url.rsplit('/').next().unwrap_or_default().to_owned();

    let contents = client::get(url).await?.bytes().clone();

    Ok(Download::new(file_name, contents).into_response())
}

/// `shop.customers.account.downloadable_products.download`.
pub async fn download(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let link = DownloadableLinkPurchased::query()
        .filter(DownloadableLinkPurchased::id.eq(id))
        .filter(DownloadableLinkPurchased::customer_id.eq(customer.id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    if link.status.as_deref() == Some("pending") {
        return Err(laravel::abort(404));
    }

    if !is_deliverable(&link).await? {
        return Err(laravel::abort(404));
    }

    if !consume_download(link.id).await? {
        session.flash(
            "warning",
            trans("shop::app.customers.account.downloadable-products.download-error", &[]),
        );

        return Ok(routes::redirect("shop.customers.account.downloadable_products.index")?.into_response());
    }

    serve_link(&link).await
}
