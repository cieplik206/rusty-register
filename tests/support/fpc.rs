//! Port of `packages/Webkul/FPC/tests/Concerns/FPCTestBench.php`: the full page cache isolated
//! for a test, pages stored in it, and the cache scopes a store's channels, locales and
//! currencies form.

use std::time::Duration;

use app::fpc::{self, CachedPage, PageRequest};
use app::models::core::{Channel, ChannelTranslation, Currency, Locale};
use app::support::core;
use app::support::faker::lexify;
use laravel::db::{self, values};
use laravel::model::create;
use serde_json::json;

use super::fake;

/// The bench's state: the second locale and currency [`FpcBench::add_second_scope`] added to the
/// current channel.
#[derive(Debug, Default)]
pub struct FpcBench {
    pub second_locale: Option<Locale>,
    pub second_currency: Option<Currency>,
}

impl FpcBench {
    pub fn new() -> Self {
        Self::default()
    }

    /// `useIsolatedPageCache()`: the page cache pointed at an in-memory store and switched on, so a
    /// test neither evicts the pages a running storefront serves nor reads what it left behind.
    pub fn use_isolated_page_cache(&self) {
        fpc::configure(true, "array");
    }

    /// `cachePage($path, $scope, $host)`: a rendered page stored for the storefront path, in the
    /// scope, the current one when `None`, and on the host, the application's when `None`.
    pub async fn cache_page(
        &self,
        path: &str,
        scope: Option<&str>,
        host: Option<&str>,
    ) -> laravel::Result<PageRequest> {
        let request = self.page_request(path, scope, host).await?;

        fpc::cache_response(
            &request,
            CachedPage {
                status: 200,
                content_type: "text/html".into(),
                body: "cached".into(),
            },
            Some(Duration::from_secs(3600)),
        )
        .await?;

        Ok(request)
    }

    /// `pageRequest($path, $scope, $host)`: the request the page cache keys the storefront path
    /// under, in the scope and on the host.
    pub async fn page_request(
        &self,
        path: &str,
        scope: Option<&str>,
        host: Option<&str>,
    ) -> laravel::Result<PageRequest> {
        let url = match host {
            Some(host) => format!("http://{host}{path}"),
            None => laravel::url::to(path),
        };

        let cache_name_suffix = match scope {
            Some(scope) => scope.to_owned(),
            None => self.current_scope().await?,
        };

        Ok(PageRequest {
            method: "GET".into(),
            url,
            cache_name_suffix,
        })
    }

    /// `currentScope()`: the scope a guest browsing the current channel, locale and currency has
    /// pages cached under.
    pub async fn current_scope(&self) -> laravel::Result<String> {
        let core = core::load().await?;
        let missing = |what: &str| laravel::Error::msg(format!("There is no current {what}."));

        let channel = core.current_channel().ok_or_else(|| missing("channel"))?;
        let locale = core.current_locale().ok_or_else(|| missing("locale"))?;
        let currency = core.current_currency().ok_or_else(|| missing("currency"))?;

        Ok(format!("{}-{}-{}-", channel.code, locale.code, currency.code))
    }

    /// `addSecondScope()`: the current channel given a second locale and currency, and the scope
    /// they form. A single-locale store can't tell a listener that forgets one scope from one that
    /// forgets them all.
    ///
    /// The locale and currency mirror `Locale::factory()->create()` and
    /// `Currency::factory()->create()`.
    pub async fn add_second_scope(&mut self) -> laravel::Result<String> {
        let core = core::load().await?;
        let channel = core
            .current_channel()
            .cloned()
            .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;

        let locale = create_locale().await?;
        let currency = create_currency().await?;

        db::table("channel_locales")
            .insert(values! { channel_id: channel.id, locale_id: locale.id })
            .await?;
        db::table("channel_currencies")
            .insert(values! { channel_id: channel.id, currency_id: currency.id })
            .await?;
        core::refresh().await?;

        let scope = format!("{}-{}-{}-", channel.code, locale.code, currency.code);

        self.second_locale = Some(locale);
        self.second_currency = Some(currency);

        Ok(scope)
    }

    /// `addChannelOnHost($host)`: a channel served on its own host, and the scope a guest's page on
    /// it is cached under.
    ///
    /// The channel mirrors `Channel::factory()->create(['hostname' => ...])`: one random currency,
    /// locale and inventory source attached, and one translation.
    pub async fn add_channel_on_host(&self, host: &str) -> laravel::Result<String> {
        let code = fake(|fake| lexify(fake, "channel_??????????"));
        let (name, meta_title, meta_description, meta_keywords) =
            fake(|fake| (fake.word(), fake.sentence(), fake.paragraph(), fake.words(5)));

        let channel = create!(Channel {
            code: code.clone(),
            theme: code,
            hostname: format!("http://{host}"),
            root_category_id: 1u32,
            default_locale_id: 1u32,
            base_currency_id: 1u32,
        })
        .await?;

        let currency_id: u32 = random_id("currencies").await?;
        let locale_id: u32 = random_id("locales").await?;
        let inventory_source_id: u32 = random_id("inventory_sources").await?;

        db::table("channel_currencies")
            .insert(values! { channel_id: channel.id, currency_id: currency_id })
            .await?;
        db::table("channel_locales")
            .insert(values! { channel_id: channel.id, locale_id: locale_id })
            .await?;
        db::table("channel_inventory_sources")
            .insert(values! { channel_id: channel.id, inventory_source_id: inventory_source_id })
            .await?;

        create!(ChannelTranslation {
            channel_id: channel.id,
            locale: "en",
            name: name,
            home_seo: json!({
                "meta_title": meta_title,
                "meta_description": meta_description,
                "meta_keywords": meta_keywords,
            }),
        })
        .await?;

        core::refresh().await?;

        let locale = Locale::query().find_or_fail(locale_id).await?;
        let currency = Currency::query().find_or_fail(currency_id).await?;

        Ok(format!("{}-{}-{}-", channel.code, locale.code, currency.code))
    }

    /// `assertPageCached($request, $message)`: the page cache still holds the request.
    pub async fn assert_page_cached(&self, request: &PageRequest, message: &str) -> laravel::Result<()> {
        assert!(fpc::has_been_cached(request).await?, "{message}");
        Ok(())
    }

    /// `assertPageNotCached($request, $message)`: the page cache no longer holds the request.
    pub async fn assert_page_not_cached(&self, request: &PageRequest, message: &str) -> laravel::Result<()> {
        assert!(!fpc::has_been_cached(request).await?, "{message}");
        Ok(())
    }
}

/// `Locale::factory()->create()`: a locale of a language code no locale has yet.
async fn create_locale() -> laravel::Result<Locale> {
    let code = loop {
        let code = fake(|fake| lexify(fake, "??"));
        if !Locale::query().filter(Locale::code.eq(&code)).exists().await? {
            break code;
        }
    };

    create!(Locale {
        code: code,
        name: fake(|fake| fake.country()),
    })
    .await
}

/// `Currency::factory()->create()`: a currency of a code no currency has yet.
async fn create_currency() -> laravel::Result<Currency> {
    let code = loop {
        let code = fake(|fake| lexify(fake, "???")).to_uppercase();
        if !Currency::query().filter(Currency::code.eq(&code)).exists().await? {
            break code;
        }
    };

    create!(Currency {
        code: code,
        name: fake(|fake| fake.word()),
        decimal: 2u32,
        group_separator: ",",
        decimal_separator: ".",
        currency_position: "left",
    })
    .await
}

/// `Model::inRandomOrder()->limit(1)`: the id of a random row of the table.
async fn random_id(table: &str) -> laravel::Result<u32> {
    db::table(table)
        .order_by(db::random())
        .value::<u32>("id")
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("The [{table}] table is empty.")))
}
