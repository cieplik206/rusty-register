//! Port of `Webkul\User\Bouncer` (the `bouncer()` helper): what the signed-in admin may do.

use serde::Serialize;
use serde_json::{Map, Value};

use crate::models::user::{Admin, PermissionType, Role};
use crate::support::acl;
use crate::support::core;
use crate::support::core::config::display;
use crate::support::translator::trans;

/// One permission of the ACL tree (`acl()->getItems()`), with the permissions nested under it.
#[derive(Debug, Clone, Serialize)]
pub struct AclTreeItem {
    pub key: String,
    pub name: String,
    /// The first route the permission guards (`Arr::wrap($item['route'])[0] ?? ''`).
    pub route: String,
    pub sort: i64,
    #[serde(serialize_with = "children_json")]
    pub children: Vec<AclTreeItem>,
}

impl AclTreeItem {
    /// The key the item sits under in its parent's collection: its last key segment.
    fn segment(&self) -> &str {
        self.key.rsplit('.').next().unwrap_or_default()
    }
}

/// A child collection keeps its items under their key segments, so it encodes as an object.
fn children_json<S: serde::Serializer>(children: &[AclTreeItem], serializer: S) -> Result<S::Ok, S::Error> {
    if children.is_empty() {
        return serializer.serialize_some(&Vec::<Value>::new());
    }

    let object: Map<String, Value> = children
        .iter()
        .map(|child| {
            (
                child.segment().to_owned(),
                serde_json::to_value(child).unwrap_or_default(),
            )
        })
        .collect();

    serializer.serialize_some(&object)
}

/// The role of the admin signed in through the `admin` guard.
pub fn signed_in_role() -> Option<Role> {
    let admin = core::try_current()?.admin()?;

    admin.role.try_loaded().cloned()
}

/// `bouncer()->canGrantPermissions($permissionType, $permissions)` for the admin of `role`: an
/// admin with all access may grant anything, any other only custom permissions they hold.
pub fn can_grant_permissions(role: Option<&Role>, permission_type: Option<&str>, permissions: &[String]) -> bool {
    let Some(role) = role else {
        return false;
    };

    if role.permission_type == PermissionType::All {
        return true;
    }

    let held = role.permission_keys();

    permission_type != Some("all") && permissions.iter().all(|permission| held.contains(permission))
}

/// `bouncer()->canGrantRole($role)` for the admin of `role`.
pub fn can_grant_role(role: Option<&Role>, granted: Option<&Role>) -> bool {
    let Some(granted) = granted else {
        return false;
    };

    can_grant_permissions(
        role,
        Some(permission_type_name(granted.permission_type)),
        &granted.permission_keys(),
    )
}

pub fn permission_type_name(permission_type: PermissionType) -> &'static str {
    match permission_type {
        PermissionType::All => "all",
        PermissionType::Custom => "custom",
    }
}

/// `(array) $value` of a request's or a row's permissions, as the strings `array_diff` compares.
pub fn permission_list(value: Option<&Value>) -> Vec<String> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items.iter().map(display).collect(),
        Some(Value::Object(items)) => items.values().map(display).collect(),
        Some(other) => vec![display(other)],
    }
}

/// `acl()->getItems()`: the ACL config nested by its dotted keys, each level sorted by `sort`,
/// with each top-level item's position before sorting.
fn acl_items() -> Vec<(usize, AclTreeItem)> {
    struct Node {
        segment: String,
        item: Option<&'static acl::AclItem>,
        children: Vec<Node>,
    }

    fn insert(nodes: &mut Vec<Node>, segments: &[&str], item: &'static acl::AclItem) {
        let Some((first, rest)) = segments.split_first() else {
            return;
        };

        let position = match nodes.iter().position(|node| node.segment == *first) {
            Some(position) => position,
            None => {
                nodes.push(Node {
                    segment: (*first).to_owned(),
                    item: None,
                    children: Vec::new(),
                });
                nodes.len() - 1
            }
        };

        if rest.is_empty() {
            nodes[position].item = Some(item);
        } else {
            insert(&mut nodes[position].children, rest, item);
        }
    }

    fn build(node: &Node, key: String) -> AclTreeItem {
        let mut children: Vec<AclTreeItem> = node
            .children
            .iter()
            .filter_map(|child| Some(build(child, child.item?.key.clone())))
            .collect();
        children.sort_by_key(|child| child.sort);

        AclTreeItem {
            key,
            name: node.item.map(|item| trans(&item.name, &[])).unwrap_or_default(),
            route: node
                .item
                .and_then(|item| item.route.first().cloned())
                .unwrap_or_default(),
            sort: node.item.map(|item| item.sort).unwrap_or_default(),
            children,
        }
    }

    let mut nodes = Vec::new();
    for item in acl::items() {
        insert(&mut nodes, &item.key.split('.').collect::<Vec<_>>(), item);
    }

    let mut items: Vec<(usize, AclTreeItem)> = nodes
        .iter()
        .enumerate()
        .map(|(position, node)| (position, build(node, node.segment.clone())))
        .collect();
    items.sort_by_key(|(_, item)| item.sort);

    items
}

/// `filterAclItems($items, $permissions)`: the items, and their children, found in `permissions`.
fn filter_acl_items(items: Vec<AclTreeItem>, permissions: &[String]) -> Vec<AclTreeItem> {
    items
        .into_iter()
        .filter(|item| permissions.contains(&item.key))
        .map(|item| AclTreeItem {
            children: filter_acl_items(item.children, permissions),
            ..item
        })
        .collect()
}

/// `bouncer()->getGrantableAclItems()` for the admin of `role`, with each top-level item's
/// position in `acl()->getItems()`.
fn grantable_items(role: Option<&Role>) -> Vec<(usize, AclTreeItem)> {
    let items = acl_items();

    if role.is_some_and(|role| role.permission_type == PermissionType::All) {
        return items;
    }

    let permissions = role.map(Role::permission_keys).unwrap_or_default();

    items
        .into_iter()
        .filter(|(_, item)| permissions.contains(&item.key))
        .map(|(position, item)| {
            (
                position,
                AclTreeItem {
                    children: filter_acl_items(item.children, &permissions),
                    ..item
                },
            )
        })
        .collect()
}

/// `bouncer()->getGrantableAclItems()` with `admin` signed in: the ACL tree an admin may grant,
/// the whole tree for a role with all access, else only the permissions its role holds.
pub async fn grantable_acl_items(admin: &Admin) -> laravel::Result<Vec<AclTreeItem>> {
    let role = Role::find(admin.role_id).await?;

    Ok(grantable_items(role.as_ref())
        .into_iter()
        .map(|(_, item)| item)
        .collect())
}

/// `json_encode(bouncer()->getGrantableAclItems())` for the signed-in admin: a list while the
/// items keep their positions, else an object keyed by them, as a PHP collection encodes.
pub fn grantable_acl_items_json() -> Value {
    let items = grantable_items(signed_in_role().as_ref());

    if items
        .iter()
        .enumerate()
        .all(|(index, (position, _))| index == *position)
    {
        return Value::Array(
            items
                .iter()
                .map(|(_, item)| serde_json::to_value(item).unwrap_or_default())
                .collect(),
        );
    }

    Value::Object(
        items
            .iter()
            .map(|(position, item)| (position.to_string(), serde_json::to_value(item).unwrap_or_default()))
            .collect(),
    )
}
