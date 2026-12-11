//! Port of `packages/Webkul/Core/src/Models/CurrencyExchangeRate.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::Currency;

#[model]
#[derive(serde::Deserialize)]
pub struct CurrencyExchangeRate {
    pub id: u32,
    pub rate: Decimal,
    pub target_currency: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "target_currency")]
    pub currency: BelongsTo<Currency>,
}

/// Port of `Core/src/Database/Factories/CurrencyExchangeRateFactory.php`. Like the PHP factory, it
/// gives no currency: pass one with `for_` or `target_currency`.
#[factory(CurrencyExchangeRate)]
pub struct CurrencyExchangeRateFactory;

impl CurrencyExchangeRateFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CurrencyExchangeRate> {
        create!(CurrencyExchangeRate {
            rate: fake.decimal(1..=100, 0),
            ..
        })
    }
}
