use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::fake::unused_language_code;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Ltr,
    Rtl,
}

#[model]
#[derive(serde::Deserialize)]
pub struct Locale {
    pub id: u32,
    pub code: String,
    pub name: String,
    #[default]
    pub direction: Direction,
    pub logo_path: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl Locale {
    /// `$locale->toArray()`: its columns and the appended `logo_url`, `Storage::url($logo_path)`
    /// or null without a logo.
    pub fn to_array(&self) -> serde_json::Value {
        let mut array = serde_json::to_value(self).unwrap_or_default();
        array["logo_url"] = serde_json::json!(
            self.logo_path
                .as_deref()
                .filter(|path| !path.is_empty())
                .map(crate::support::storage::url)
        );

        array
    }

    pub fn direction_str(&self) -> &'static str {
        match self.direction {
            Direction::Ltr => "ltr",
            Direction::Rtl => "rtl",
        }
    }
}

/// Port of `Core/src/Database/Factories/LocaleFactory.php`.
#[factory(Locale)]
pub struct LocaleFactory;

impl LocaleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Locale> {
        create!(Locale {
            code: unused_language_code(fake),
            name: fake.country(),
            direction: Direction::Ltr,
        })
    }

    pub fn rtl(self) -> Self {
        self.state(|locale, _| locale.direction(Direction::Rtl))
    }
}
