//! Bagisto's access control list (`config('acl')`, the `acl()` helper).

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

/// One permission of the ACL tree, `sales.orders` under `sales`.
#[derive(Debug, Clone, Deserialize)]
pub struct AclItem {
    pub key: String,
    pub name: String,
    #[serde(default, deserialize_with = "one_or_many")]
    pub route: Vec<String>,
    #[serde(default)]
    pub sort: i64,
}

fn one_or_many<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }

    Ok(match Option::<OneOrMany>::deserialize(deserializer)? {
        None => Vec::new(),
        Some(OneOrMany::One(route)) => vec![route],
        Some(OneOrMany::Many(routes)) => routes,
    })
}

/// The ACL items in their configured order.
pub fn items() -> &'static [AclItem] {
    static ITEMS: OnceLock<Vec<AclItem>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        crate::support::core::config::get("acl")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default()
    })
}

/// `acl()->getRoles()`: the permission guarding each route name. When two items list the same
/// route, the later one wins, as with Laravel's `flatMap`.
pub fn roles() -> &'static HashMap<String, String> {
    static ROLES: OnceLock<HashMap<String, String>> = OnceLock::new();
    ROLES.get_or_init(|| {
        let mut roles = HashMap::new();
        for item in items() {
            for route in &item.route {
                roles.insert(route.clone(), item.key.clone());
            }
        }
        roles
    })
}

pub fn item(key: &str) -> Option<&'static AclItem> {
    items().iter().find(|item| item.key == key)
}

/// `bouncer()->hasPermission($permission)`: whether the signed-in admin's role grants it.
pub fn has_permission(permission: &str) -> bool {
    let admin = crate::support::core::try_current().and_then(|core| core.admin());

    crate::http::auth::admin::has_permission(admin.as_deref(), permission)
}
