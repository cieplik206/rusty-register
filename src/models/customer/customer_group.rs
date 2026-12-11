//! Port of `packages/Webkul/Customer/src/Models/CustomerGroup.php`.

use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::Customer;
use crate::support::faker::lexify;
use crate::support::php;

#[model]
pub struct CustomerGroup {
    pub id: u32,
    pub code: String,
    pub name: String,
    #[default]
    pub is_user_defined: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many]
    pub customers: HasMany<Customer>,
}

/// Port of `packages/Webkul/Customer/src/Database/Factories/CustomerGroupFactory.php`.
#[factory(CustomerGroup)]
pub struct CustomerGroupFactory;

impl CustomerGroupFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CustomerGroup> {
        create!(CustomerGroup {
            name: php::ucfirst(&fake.word()),
            is_user_defined: true,
            code: lexify(fake, "group_??????????"),
        })
    }
}
