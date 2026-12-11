//! `system_config()`: the configuration tree the admin's configuration pages render, with
//! `SystemConfig\Item` and `SystemConfig\ItemField` as the views call them.

use std::sync::Arc;

use minijinja::value::{Enumerator, Object, ObjectRepr, Value, from_args};
use minijinja::{Error, ErrorKind, State};

use crate::support::core::system_config::{Item, ItemField, OptionSources, SystemConfig};
use crate::support::core::{self, Core};

/// The core view data the handler loads the option providers into, which the views can't query.
pub const OPTION_SOURCES: &str = "systemConfigOptionSources";

/// `system_config()`.
pub fn system_config() -> Value {
    Value::from_object(SystemConfigObject)
}

/// `view()->exists($name)`: whether the Blade view `name` was ported.
pub fn view_exists(state: &State<'_, '_>, name: &str) -> bool {
    state.env().get_template(&super::resolve_shop_view(name)).is_ok()
}

fn current_core() -> Result<Arc<Core>, Error> {
    core::try_current().ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidOperation,
            "system_config() needs the core_context middleware or core::load() before rendering",
        )
    })
}

/// The tree, with the option lists the handler loaded.
fn tree(core: &Core) -> SystemConfig {
    let sources = core
        .view_data(OPTION_SOURCES)
        .and_then(|sources| serde_json::from_value::<OptionSources>(sources).ok())
        .unwrap_or_default();

    SystemConfig::build(&sources)
}

#[derive(Debug)]
struct SystemConfigObject;

impl Object for SystemConfigObject {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        let core = current_core()?;

        match method {
            "getItems" => Ok(Value::from_iter(tree(&core).items().iter().cloned().map(item))),
            "getActiveConfigurationItem" => {
                let param = |name: &str| {
                    core.request()
                        .route_params
                        .iter()
                        .find(|(key, _)| key == name)
                        .map(|(_, value)| value.clone())
                };

                let config = tree(&core);

                Ok(config
                    .active_item(param("slug").as_deref(), param("slug2").as_deref())
                    .cloned()
                    .map_or_else(|| Value::from(()), item))
            }
            "getConfigData" => {
                let (field, channel, locale): (&str, Option<&str>, Option<&str>) = from_args(args)?;

                Ok(Value::from_serialize(core.config_data_in(field, channel, locale)))
            }
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("system_config()->{method}() is not ported"),
            )),
        }
    }
}

fn item(item: Item) -> Value {
    Value::from_object(ItemObject(item))
}

fn field(field: ItemField) -> Value {
    Value::from_object(FieldObject(field))
}

/// `Webkul\Core\SystemConfig\Item`: its public properties, and its methods.
#[derive(Debug)]
struct ItemObject(Item);

const ITEM_PROPERTIES: [&str; 10] = [
    "children",
    "fields",
    "icon",
    "icon_class",
    "info",
    "key",
    "name",
    "route",
    "sort",
    "layout",
];

impl Object for ItemObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Map
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        let key = key.as_str()?;

        ITEM_PROPERTIES
            .contains(&key)
            .then(|| Value::from_serialize(&self.0.to_json()[key]))
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Str(&ITEM_PROPERTIES)
    }

    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, _args: &[Value]) -> Result<Value, Error> {
        let item = &self.0;

        Ok(match method {
            "getName" => Value::from(item.name.as_str()),
            "getInfo" => Value::from(item.info.clone()),
            "getKey" => Value::from(item.key.as_str()),
            "getIcon" => Value::from(item.icon.clone()),
            "getIconClass" => Value::from(item.icon_class.clone()),
            "getRoute" => Value::from(item.route.clone()),
            "haveChildren" => Value::from(!item.children.is_empty()),
            "getChildren" => Value::from_iter(
                item.children
                    .iter()
                    .map(|child| (child.slot.clone(), self::item(child.clone()))),
            ),
            "getFields" => Value::from_iter(item.fields().into_iter().map(field)),
            "showsTitleSection" => Value::from(item.shows("title_section")),
            "showsSaveButton" => Value::from(item.shows("save_button")),
            "showsChannelSwitcher" => Value::from(item.shows("channel_switcher")),
            "showsLocaleSwitcher" => Value::from(item.shows("locale_switcher")),
            _ => {
                return Err(Error::new(
                    ErrorKind::UnknownMethod,
                    format!("Item::{method}() is not ported"),
                ));
            }
        })
    }
}

/// `Webkul\Core\SystemConfig\ItemField`: its public properties, and its methods.
#[derive(Debug)]
struct FieldObject(ItemField);

const FIELD_PROPERTIES: [&str; 14] = [
    "item_key",
    "name",
    "title",
    "info",
    "type",
    "path",
    "validation",
    "depends",
    "default",
    "channel_based",
    "locale_based",
    "placeholder",
    "options",
    "is_visible",
];

impl Object for FieldObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Map
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        let key = key.as_str()?;

        FIELD_PROPERTIES
            .contains(&key)
            .then(|| Value::from_serialize(&self.0.to_json()[key]))
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Str(&FIELD_PROPERTIES)
    }

    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        let field = &self.0;

        Ok(match method {
            "getName" => Value::from(field.name.as_str()),
            "getInfo" => Value::from(field.info.clone().unwrap_or_default()),
            "getTitle" => Value::from(field.title.as_str()),
            "getType" => Value::from(field.r#type.as_str()),
            "getPath" => Value::from(field.path.clone()),
            "getItemKey" => Value::from(field.item_key.as_str()),
            "getValidations" => Value::from(field.validations()),
            "getDepends" => Value::from(field.depends.clone()),
            "getDefault" => Value::from(field.default.clone()),
            "getChannelBased" => Value::from(field.channel_based),
            "getLocaleBased" => Value::from(field.locale_based),
            "getNameKey" => Value::from(field.name_key()),
            "isRequired" => Value::from(field.is_required()),
            "getPlaceholder" => Value::from(field.placeholder.clone()),
            "getOptions" => Value::from_serialize(&field.options),
            "toArray" => Value::from_serialize(field.to_array()),
            "getNameField" => {
                let (key,): (Option<&str>,) = from_args(args)?;
                Value::from(field.name_field(key.filter(|key| !key.is_empty())))
            }
            "getDependFieldName" => Value::from(field.depend_field_name()),
            "getDependFieldValue" => Value::from(field.depend_field_value()),
            _ => {
                return Err(Error::new(
                    ErrorKind::UnknownMethod,
                    format!("ItemField::{method}() is not ported"),
                ));
            }
        })
    }
}
