use laravel::model::{Faker, HasOne, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::CurrencyExchangeRate;
use crate::models::fake::unused_currency_code;

#[model(table = "currencies")]
#[derive(serde::Deserialize)]
pub struct Currency {
    pub id: u32,
    pub code: String,
    pub name: String,
    pub symbol: Option<String>,
    #[default]
    pub decimal: u32,
    #[default]
    pub group_separator: String,
    #[default]
    pub decimal_separator: String,
    pub currency_position: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_one(foreign_key = "target_currency")]
    pub exchange_rate: HasOne<Option<CurrencyExchangeRate>>,
}

/// Port of `Core/src/Database/Factories/CurrencyFactory.php`.
#[factory(Currency)]
pub struct CurrencyFactory;

impl CurrencyFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Currency> {
        create!(Currency {
            code: unused_currency_code(fake),
            name: fake.word(),
            decimal: 2u32,
            group_separator: ",",
            decimal_separator: ".",
            currency_position: "left",
        })
    }
}
