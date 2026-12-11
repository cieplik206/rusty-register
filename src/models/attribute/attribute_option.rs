//! Port of `packages/Webkul/Attribute/src/Models/AttributeOption.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use super::Attribute;

#[model]
pub struct AttributeOption {
    pub id: u32,
    pub attribute_id: u32,
    pub admin_name: Option<String>,
    pub sort_order: Option<i32>,
    pub swatch_value: Option<String>,

    #[belongs_to]
    pub attribute: BelongsTo<Attribute>,
}

impl AttributeOption {
    /// Port of `AttributeOption::swatch_value_url` (`$option->swatch_value_url`): the url of an
    /// image swatch's stored file, `None` for a color or text swatch. PHP reads the lazily loaded
    /// attribute's swatch type, so this loads it.
    pub async fn swatch_value_url(&self) -> laravel::Result<Option<String>> {
        let Some(path) = self.swatch_value.as_deref().filter(|path| !path.is_empty()) else {
            return Ok(None);
        };

        let is_image = Attribute::find(self.attribute_id)
            .await?
            .is_some_and(|attribute| attribute.swatch_type.as_deref() == Some("image"));

        if !is_image {
            return Ok(None);
        }

        Ok(Some(laravel::storage::url(path).await?))
    }
}

/// Port of `Attribute/src/Database/Factories/AttributeOptionFactory.php`. Like the PHP factory, it
/// gives no attribute: pass one with `for_`, `has` or `attribute_id`.
#[factory(AttributeOption)]
pub struct AttributeOptionFactory;

impl AttributeOptionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AttributeOption> {
        create!(AttributeOption {
            admin_name: fake.word(),
            sort_order: fake.number(0..=9),
            ..
        })
    }
}
