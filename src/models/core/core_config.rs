use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model(table = "core_config")]
pub struct CoreConfig {
    pub id: u32,
    pub code: String,
    pub value: String,
    pub channel_code: Option<String>,
    pub locale_code: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Port of `Core/src/Database/Factories/CoreConfigFactory.php`, which defines no column: pass the
/// `code` and `value`.
#[factory(CoreConfig)]
pub struct CoreConfigFactory;

impl CoreConfigFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<CoreConfig> {
        create!(CoreConfig { .. })
    }
}
