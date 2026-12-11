use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PermissionType {
    All,
    Custom,
}

#[model]
pub struct Role {
    pub id: u32,
    pub name: String,
    pub description: Option<String>,
    pub permission_type: PermissionType,
    pub permissions: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl Role {
    /// The permission keys of a custom role.
    pub fn permission_keys(&self) -> Vec<String> {
        self.permissions
            .as_ref()
            .and_then(serde_json::Value::as_array)
            .map(|keys| keys.iter().filter_map(|key| key.as_str().map(str::to_owned)).collect())
            .unwrap_or_default()
    }
}

#[factory(Role)]
pub struct RoleFactory;

impl RoleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Role> {
        let name: String = fake
            .name()
            .chars()
            .filter(|c| c.is_ascii_alphabetic() || *c == ' ')
            .collect();
        let permission_type = if fake.boolean(50) {
            PermissionType::Custom
        } else {
            PermissionType::All
        };

        create!(Role { name, permission_type })
    }
}
