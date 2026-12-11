//! Port of `packages/Webkul/Attribute/src/Models/AttributeFamily.php`.

use laravel::model::{Faker, IntoCreate, create, factory, model};

use crate::models::fake::lexify;

#[model]
pub struct AttributeFamily {
    pub id: u32,
    pub code: String,
    pub name: String,
    #[default]
    pub status: bool,
    #[default]
    pub is_user_defined: bool,
}

impl AttributeFamily {
    /// `AttributeFamily::DEFAULT_CODE`: the code of the family the installer seeds.
    pub const DEFAULT_CODE: &'static str = "default";

    /// Port of `AttributeFamily::getConfigurableAttributesAttribute`
    /// (`$family->configurable_attributes`): the family's select attributes that can be used to
    /// configure variants.
    pub async fn configurable_attributes(&self) -> laravel::Result<Vec<super::Attribute>> {
        crate::attribute::attributes::configurable_attributes(self.id).await
    }
}

/// Port of `Attribute/src/Database/Factories/AttributeFamilyFactory.php`.
#[factory(AttributeFamily)]
pub struct AttributeFamilyFactory;

impl AttributeFamilyFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AttributeFamily> {
        create!(AttributeFamily {
            name: fake.word(),
            code: lexify(fake, "family_??????????"),
            is_user_defined: fake.boolean(50),
            status: false,
        })
    }
}
