//! Port of `packages/Webkul/Customer/src/Models/Customer.php`.

use laravel::mail::Address;
use laravel::model::{BelongsTo, Faker, FillValue, HasMany, IntoCreate, create, factory, model};
use laravel::notification::ReceivesMail;
use laravel::time::Timestamp;
use laravel::time::civil;

use super::{CustomerAddress, CustomerGroup};
use crate::support::faker::{letters_only, safe_email};

#[model]
pub struct Customer {
    pub id: u32,
    pub first_name: String,
    pub last_name: String,
    pub gender: Option<String>,
    pub date_of_birth: Option<civil::Date>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub image: Option<String>,
    #[default]
    pub status: i8,
    #[serde(skip_serializing)]
    pub password: Option<String>,
    #[serde(skip_serializing)]
    pub api_token: Option<String>,
    pub customer_group_id: Option<u32>,
    pub channel_id: Option<u32>,
    #[default]
    pub subscribed_to_news_letter: bool,
    #[default]
    pub is_verified: bool,
    #[default]
    pub is_suspended: u8,
    #[serde(skip_serializing)]
    pub token: Option<String>,
    #[serde(skip_serializing)]
    pub remember_token: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "customer_group_id")]
    pub group: BelongsTo<Option<CustomerGroup>>,
    #[has_many]
    pub addresses: HasMany<CustomerAddress>,
}

/// Customers receive their notifications by email, addressed to their name.
impl ReceivesMail for Customer {
    fn mail_address(&self) -> Option<Address> {
        let email = self.email.as_deref()?;

        Some(Address::new(email).with_name(format!("{} {}", self.first_name, self.last_name)))
    }
}

/// Port of `packages/Webkul/Customer/src/Database/Factories/CustomerFactory.php`.
#[factory(Customer)]
pub struct CustomerFactory;

impl CustomerFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Customer> {
        create!(Customer {
            first_name: letters_only(&fake.first_name()),
            last_name: letters_only(&fake.last_name()),
            gender: *fake.pick(&["male", "female", "other"]),
            email: safe_email(fake),
            status: 1,
            password: Hashed(fake.alphanumeric(12)),
            customer_group_id: 2u32,
            channel_id: 1u32,
            is_verified: true,
            created_at: laravel::now(),
            updated_at: laravel::now(),
        })
    }

    pub fn male(self) -> Self {
        self.state(|customer, _| customer.gender("Male"))
    }

    pub fn female(self) -> Self {
        self.state(|customer, _| customer.gender("Female"))
    }
}

/// `Hash::make($password)` for the plain-text `password` column the customer guard checks.
struct Hashed(String);

impl FillValue<Option<String>> for Hashed {
    async fn fill(self) -> laravel::Result<Option<String>> {
        Ok(Some(laravel::hash::make(self.0).await?.into_string()))
    }
}
