//! Port of `packages/Webkul/Customer/src/Models/CustomerAddress.php`: the `addresses` rows of
//! type `customer`, an address a customer keeps in their address book.

use laravel::model::{BelongsTo, Faker, FillValue, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::Customer;
use crate::models::core::CountryState;
use crate::support::faker::{e164_phone_number, letters_only, safe_email};

#[model(table = "addresses")]
pub struct CustomerAddress {
    pub id: u32,
    pub address_type: String,
    pub parent_address_id: Option<u32>,
    pub customer_id: Option<u32>,
    pub cart_id: Option<u32>,
    pub order_id: Option<u32>,
    pub first_name: String,
    pub last_name: String,
    pub gender: Option<String>,
    pub company_name: Option<String>,
    pub address: String,
    pub city: String,
    pub state: Option<String>,
    pub country: Option<String>,
    pub postcode: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub vat_id: Option<String>,
    #[default]
    pub default_address: bool,
    #[default]
    pub use_for_shipping: bool,
    pub additional: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub customer: BelongsTo<Option<Customer>>,
}

impl CustomerAddress {
    pub const ADDRESS_TYPE: &str = "customer";
}

/// Port of `packages/Webkul/Customer/src/Database/Factories/CustomerAddressFactory.php`.
#[factory(CustomerAddress)]
pub struct CustomerAddressFactory;

impl CustomerAddressFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CustomerAddress> {
        let country = fake.country_code();
        let fallback = fake.state();

        create!(CustomerAddress {
            company_name: fake.company(),
            vat_id: italian_vat(fake),
            email: safe_email(fake),
            first_name: letters_only(&fake.first_name()),
            last_name: letters_only(&fake.last_name()),
            address: fake.street_address(),
            state: StateOf::new(fake, &country, fallback),
            country,
            city: fake.city(),
            postcode: fake.number(11111..=99999).to_string(),
            phone: e164_phone_number(fake),
            default_address: fake.boolean(50),
            address_type: CustomerAddress::ADDRESS_TYPE,
        })
    }
}

/// `\Faker\Factory::create('it_IT')->vat()`: an Italian VAT number, `IT` and eleven digits.
fn italian_vat(fake: &mut Faker) -> String {
    crate::support::faker::numerify(fake, "IT###########")
}

/// The factories' `stateOf($country)`: the code of one of the seeded states of the country, or the
/// fallback when none is seeded.
pub(crate) struct StateOf {
    country: String,
    fallback: String,
    pick: u32,
}

impl StateOf {
    pub(crate) fn new(fake: &mut Faker, country: &str, fallback: String) -> Self {
        Self {
            country: country.to_owned(),
            fallback,
            pick: fake.number(0..=u32::MAX),
        }
    }
}

impl FillValue<Option<String>> for StateOf {
    async fn fill(self) -> laravel::Result<Option<String>> {
        let codes: Vec<String> = CountryState::query()
            .filter(CountryState::country_code.eq(&self.country))
            .pluck(CountryState::code)
            .await?
            .into_iter()
            .flatten()
            .collect();

        Ok(Some(match codes.len() {
            0 => self.fallback,
            count => codes[self.pick as usize % count].clone(),
        }))
    }
}
