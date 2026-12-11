use laravel::db;
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde_json::json;

use super::{Currency, Locale};
use crate::models::fake::{lexify, paragraph};
use crate::models::inventory::InventorySource;

#[model]
#[derive(serde::Deserialize)]
pub struct Channel {
    pub id: u32,
    pub code: String,
    pub timezone: Option<String>,
    pub theme: Option<String>,
    pub hostname: Option<String>,
    pub logo: Option<String>,
    pub favicon: Option<String>,
    pub home_seo: Option<serde_json::Value>,
    #[default]
    pub is_maintenance_on: bool,
    pub allowed_ips: Option<String>,
    pub root_category_id: Option<u32>,
    pub default_locale_id: u32,
    pub base_currency_id: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many]
    pub translations: HasMany<ChannelTranslation>,
    #[belongs_to_many(table = "channel_locales")]
    pub locales: BelongsToMany<Locale>,
    #[belongs_to_many(table = "channel_currencies")]
    pub currencies: BelongsToMany<Currency>,
    #[belongs_to_many(table = "channel_inventory_sources")]
    pub inventory_sources: BelongsToMany<InventorySource>,
}

impl Channel {
    /// `Channel::resolveLocaleCode($localeCode)`: the code when the channel has the locale, else the
    /// code of its default locale.
    pub async fn resolve_locale_code(&self, locale_code: Option<&str>) -> laravel::Result<String> {
        if let Some(code) = locale_code {
            let has_locale = self.locales().query().filter(Locale::code.eq(code)).exists().await?;

            if has_locale {
                return Ok(code.to_owned());
            }
        }

        Ok(Locale::find_or_fail(self.default_locale_id).await?.code)
    }
}

/// Port of `Core/src/Database/Factories/ChannelFactory.php`, with its `configure()`: each channel
/// gets a translation, and one random currency, locale and inventory source.
#[factory(Channel)]
pub struct ChannelFactory;

impl ChannelFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Channel> {
        let code = lexify(fake, "channel_??????????");

        create!(Channel {
            theme: &code,
            code,
            hostname: format!("http://{}", fake.ipv4()),
            root_category_id: 1u32,
            default_locale_id: 1u32,
            base_currency_id: 1u32,
        })
        .has(
            Channel::translations,
            ChannelTranslation::factory().after_creating(attach_random_relations),
        )
    }
}

/// `configure()`'s `hasAttached` of one random currency, locale and inventory source. A
/// definition can't query, so the translation `configure()` also creates attaches them once the
/// channel exists.
async fn attach_random_relations(translation: ChannelTranslation) -> laravel::Result<()> {
    let channel = Channel::find_or_fail(translation.channel_id).await?;

    if let Some(currency) = Currency::query().order_by(db::random()).first().await? {
        channel.currencies().attach(&currency).await?;
    }
    if let Some(locale) = Locale::query().order_by(db::random()).first().await? {
        channel.locales().attach(&locale).await?;
    }
    if let Some(source) = InventorySource::query().order_by(db::random()).first().await? {
        channel.inventory_sources().attach(&source).await?;
    }

    Ok(())
}

#[model]
#[derive(serde::Deserialize)]
pub struct ChannelTranslation {
    pub id: u64,
    pub channel_id: u32,
    pub locale: String,
    pub name: String,
    pub description: Option<String>,
    pub maintenance_mode_text: Option<String>,
    pub logo_alt: Option<String>,
    pub home_seo: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub channel: BelongsTo<Channel>,
}

/// Port of `Core/src/Database/Factories/ChannelTranslationFactory.php`. Like the PHP factory, it
/// gives no channel: create it through `Channel::translations` or pass `channel_id`.
#[factory(ChannelTranslation)]
pub struct ChannelTranslationFactory;

impl ChannelTranslationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ChannelTranslation> {
        let home_seo = json!({
            "meta_title": fake.sentence(),
            "meta_description": paragraph(fake),
            "meta_keywords": fake.words(5),
        });

        create!(ChannelTranslation {
            locale: "en",
            name: fake.word(),
            home_seo,
            ..
        })
    }
}
