//! Port of `packages/Webkul/Sitemap/src/Jobs/ProcessSitemap.php`: writing a sitemap's files.

use laravel::db::{self, col};
use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::storage;
use serde_json::{Map, Value, json};

use super::writer::{self, Url};
use super::{clean_path, delete_from_storage};
use crate::models::category::Category;
use crate::models::cms::Page;
use crate::models::core::Channel;
use crate::models::product::Product;
use crate::models::sitemap::Sitemap;
use crate::support::core::config::is_truthy;
use crate::support::core::{self, Core};
use crate::support::{routes, translator};

/// `ProcessSitemap::dispatch($sitemap)`: the job the admin's sitemap actions queue.
#[derive(Queueable)]
pub struct ProcessSitemap {
    pub sitemap: Sitemap,
}

#[job]
impl ProcessSitemap {
    async fn handle(self) -> laravel::Result<()> {
        process_sitemap(&self.sitemap).await
    }
}

/// One generation of a sitemap: the items of the channel being written and the files written.
struct Generation<'a> {
    sitemap: &'a Sitemap,
    core: &'a Core,
    batch_processed: u32,
    /// The items waiting for the next file; an item that makes no tag still counts.
    items_to_be_processed: Vec<Option<Url>>,
    generated_sitemaps: Vec<String>,
    max_urls_per_file: usize,
}

/// `(new ProcessSitemap($sitemap))->handle()`: writes the sitemap's index and the sitemaps of each
/// of its channels to the public disk, readable by the web server, and records their paths.
pub async fn process_sitemap(sitemap: &Sitemap) -> laravel::Result<()> {
    let core = core::load().await?;

    if !is_truthy(&core.config_data("general.sitemap.settings.enabled")) {
        return Ok(());
    }

    delete_from_storage(sitemap).await?;

    let channels = match sitemap.channels.try_loaded() {
        Some(channels) => channels.to_vec(),
        None => sitemap.channels().query().order_by(Channel::id).get().await?,
    };

    if channels.is_empty() {
        return Ok(());
    }

    let max_urls_per_file = core
        .config_str("general.sitemap.file_limits.max_url_per_file")
        .trim()
        .parse::<usize>()
        .unwrap_or_default();

    let mut generation = Generation {
        sitemap,
        core: &core,
        batch_processed: 0,
        items_to_be_processed: Vec::new(),
        generated_sitemaps: Vec::new(),
        max_urls_per_file,
    };

    let mut channel_results = Map::new();
    for channel in &channels {
        channel_results.insert(channel.id.to_string(), generation.process_channel(channel).await?);
    }

    let mut additional = match &sitemap.additional {
        Some(Value::Object(additional)) => additional.clone(),
        _ => Map::new(),
    };
    additional.insert("channels".to_owned(), Value::Object(channel_results));

    update!(Sitemap::query().filter(Sitemap::id.eq(sitemap.id)) {
        generated_at: laravel::now().timestamp(),
        additional: Some(Value::Object(additional)),
    })
    .await?;

    Ok(())
}

impl Generation<'_> {
    /// `processChannel($channel)`: the home page, the channel's categories, products and pages,
    /// written in files of `max_url_per_file` items, then the channel's index.
    async fn process_channel(&mut self, channel: &Channel) -> laravel::Result<Value> {
        self.batch_processed = 0;
        self.items_to_be_processed = Vec::new();
        self.generated_sitemaps = Vec::new();

        let base_url = channel_base_url(channel);

        self.process_items(channel, vec![Some(Url::create(format!("{base_url}/")))])
            .await?;

        self.process_categories(channel, &base_url).await?;

        let product_ids: Vec<u32> = db::table("product_channels")
            .filter(col("channel_id").eq(channel.id))
            .select(["product_id"])
            .pluck("product_id")
            .await?;
        let products = Product::query()
            .filter(Product::id.is_in(product_ids))
            .order_by(Product::id)
            .get()
            .await?;
        for chunk in products.chunks(100) {
            let mut items = Vec::new();
            for product in chunk {
                items.push(product_tag(product, &base_url).await?);
            }
            self.process_items(channel, items).await?;
        }

        let page_ids: Vec<u32> = db::table("cms_page_channels")
            .filter(col("channel_id").eq(channel.id))
            .select(["cms_page_id"])
            .pluck("cms_page_id")
            .await?;
        let pages = Page::query()
            .filter(Page::id.is_in(page_ids))
            .order_by(Page::id)
            .get()
            .await?;
        for chunk in pages.chunks(100) {
            let mut items = Vec::new();
            for page in chunk {
                items.push(page_tag(page, &base_url).await?);
            }
            self.process_items(channel, items).await?;
        }

        if !self.items_to_be_processed.is_empty() {
            self.generate_sitemap(channel).await?;
        }

        let index = self.generate_sitemap_index(channel, &base_url).await?;

        Ok(json!({
            "hostname": base_url,
            "index": index,
            "sitemaps": self.generated_sitemaps,
        }))
    }

    /// `processCategories($channel)`: the categories under the channel's root.
    async fn process_categories(&mut self, channel: &Channel, base_url: &str) -> laravel::Result<()> {
        let Some(root) = Category::find(channel.root_category_id.unwrap_or_default()).await? else {
            return Ok(());
        };

        let categories = Category::query()
            .filter(Category::_lft.ge(root._lft + 1))
            .filter(Category::_lft.le(root._rgt.saturating_sub(1)))
            .order_by(Category::id)
            .get()
            .await?;

        let root_category_ids: Vec<u32> = self
            .core
            .all_channels()
            .iter()
            .filter_map(|channel| channel.root_category_id)
            .collect();

        for chunk in categories.chunks(100) {
            let mut items = Vec::new();
            for category in chunk {
                items.push(category_tag(category, &root_category_ids, base_url).await?);
            }
            self.process_items(channel, items).await?;
        }

        Ok(())
    }

    /// `processItems($channel, $items)`: a file is written each time `max_url_per_file` items wait.
    async fn process_items(&mut self, channel: &Channel, items: Vec<Option<Url>>) -> laravel::Result<()> {
        for item in items {
            self.items_to_be_processed.push(item);

            if self.items_to_be_processed.len() == self.max_urls_per_file {
                self.generate_sitemap(channel).await?;
            }
        }

        Ok(())
    }

    /// `generateSitemap($channel)`: writes the waiting items as the channel's next file.
    async fn generate_sitemap(&mut self, channel: &Channel) -> laravel::Result<()> {
        self.batch_processed += 1;

        let urls: Vec<Url> = self.items_to_be_processed.drain(..).flatten().collect();

        let path = self.build_file_path(channel, Some(self.batch_processed));

        storage::disk("public")?.put(&path, writer::sitemap(&urls)).await?;

        self.generated_sitemaps.push(path);

        Ok(())
    }

    /// `generateSitemapIndex($channel, $baseUrl)`: the channel's index of its files.
    async fn generate_sitemap_index(&self, channel: &Channel, base_url: &str) -> laravel::Result<String> {
        let urls: Vec<String> = self
            .generated_sitemaps
            .iter()
            .map(|path| format!("{base_url}/storage/{}", path.trim_start_matches('/')))
            .collect();

        let path = self.build_file_path(channel, None);

        storage::disk("public")?
            .put(&path, writer::sitemap_index(&urls))
            .await?;

        Ok(path)
    }

    /// `buildFilePath($channel, $batch)`.
    fn build_file_path(&self, channel: &Channel, batch: Option<u32>) -> String {
        let suffix = batch.map(|batch| format!("-{batch}")).unwrap_or_default();
        let (name, extension) = match self.sitemap.file_name.rsplit_once('.') {
            Some((name, extension)) => (name, extension),
            None => (self.sitemap.file_name.as_str(), ""),
        };

        clean_path(&format!(
            "sitemaps/{}/{}/{}-{}-{}{}.{}",
            channel.code, self.sitemap.path, name, self.sitemap.id, channel.id, suffix, extension
        ))
    }
}

/// `channelBaseUrl($channel)`: the channel's hostname as a URL, else `config('app.url')`.
pub(crate) fn channel_base_url(channel: &Channel) -> String {
    let hostname = channel.hostname.clone().unwrap_or_default();
    let hostname = hostname.trim().trim_end_matches('/');

    if hostname.is_empty() {
        return laravel::config().app.url.trim_end_matches('/').to_owned();
    }

    let lower = hostname.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        hostname.to_owned()
    } else {
        format!("https://{hostname}")
    }
}

/// `route($name, $slug)` on the channel's origin.
fn storefront_url(base_url: &str, route: &str, slug: &str) -> String {
    let path = routes::path(route, vec![routes::Param::Positional(slug.to_owned())]).unwrap_or_default();

    format!("{base_url}{path}")
}

/// A translated column of a row in the app's locale, else the fallback locale.
async fn translated(table: &str, key: &str, id: u32, column: &str) -> laravel::Result<Option<String>> {
    for locale in [translator::locale(), translator::fallback_locale()] {
        let value: Option<Option<String>> = db::table(table)
            .filter(col(key).eq(id))
            .filter(col("locale").eq(locale.as_str()))
            .value(column)
            .await?;

        if let Some(value) = value {
            return Ok(value);
        }
    }

    Ok(None)
}

/// Port of `Webkul\Sitemap\Models\Category::toSitemapTag`: no tag for a category without a slug,
/// a disabled one or a channel's root.
async fn category_tag(category: &Category, root_category_ids: &[u32], base_url: &str) -> laravel::Result<Option<Url>> {
    let slug = translated("category_translations", "category_id", category.id, "slug")
        .await?
        .filter(|slug| !slug.is_empty());

    let Some(slug) = slug else {
        return Ok(None);
    };

    if !category.status || root_category_ids.contains(&category.id) {
        return Ok(None);
    }

    Ok(Some(
        Url::create(storefront_url(base_url, "shop.product_or_category.index", &slug))
            .last_modified(category.updated_at),
    ))
}

/// Port of `Webkul\Sitemap\Models\Product::toSitemapTag`: no tag for a product without a URL key,
/// a disabled one or one not visible on its own.
async fn product_tag(product: &Product, base_url: &str) -> laravel::Result<Option<Url>> {
    let url_key = product.attribute_value("url_key").await?;
    let url_key = url_key.as_str().filter(|key| !key.is_empty() && *key != "0");

    let Some(url_key) = url_key else {
        return Ok(None);
    };

    if !is_truthy(&product.attribute_value("status").await?)
        || !is_truthy(&product.attribute_value("visible_individually").await?)
    {
        return Ok(None);
    }

    Ok(Some(
        Url::create(storefront_url(base_url, "shop.product_or_category.index", url_key))
            .last_modified(product.updated_at),
    ))
}

/// Port of `Webkul\Sitemap\Models\Page::toSitemapTag`: no tag for a page without a URL key.
async fn page_tag(page: &Page, base_url: &str) -> laravel::Result<Option<Url>> {
    let url_key = translated("cms_page_translations", "cms_page_id", page.id, "url_key")
        .await?
        .filter(|key| !key.is_empty() && key != "0");

    let Some(url_key) = url_key else {
        return Ok(None);
    };

    Ok(Some(
        Url::create(storefront_url(base_url, "shop.cms.page", &url_key)).last_modified(page.updated_at),
    ))
}
