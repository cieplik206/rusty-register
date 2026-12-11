//! `core()` in templates, with the PHP method names of `Webkul\Core\Core`.

use std::sync::Arc;

use minijinja::value::{Object, Value, from_args};
use minijinja::{Error, ErrorKind, State};

use crate::models::core::{Channel, Locale};
use crate::support::core::{self, Core};
use crate::support::php;

#[derive(Debug)]
pub struct CoreObject;

impl Object for CoreObject {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        let core = core::try_current().ok_or_else(|| {
            Error::new(
                ErrorKind::InvalidOperation,
                "core() needs the core_context middleware or core::load() before rendering",
            )
        })?;

        call(&core, method, args)
    }
}

fn call(core: &Core, method: &str, args: &[Value]) -> Result<Value, Error> {
    let value = match method {
        "getConfigData" => {
            let (field, channel, locale): (&str, Option<&str>, Option<&str>) = from_args(args)?;
            Value::from_serialize(core.config_data_in(field, channel, locale))
        }
        "getCurrentChannel" => channel(core, core.current_channel()),
        "getCurrentChannelCode" => Value::from_serialize(core.current_channel_code()),
        "getDefaultChannel" => channel(core, core.default_channel()),
        "getDefaultChannelCode" => Value::from_serialize(core.default_channel_code()),
        "getRequestedChannel" => channel(core, core.requested_channel()),
        "getRequestedChannelCode" => Value::from_serialize(core.requested_channel_code()),
        "getAllChannels" => Value::from_iter(
            core.all_channels()
                .iter()
                .map(|channel| super::channel::channel_value(core, channel)),
        ),
        "getChannelName" => {
            let (channel,): (Value,) = from_args(args)?;
            let id = channel.get_attr("id")?.as_i64().unwrap_or_default();
            let name = u32::try_from(id)
                .ok()
                .and_then(|id| core.channel_by_id(id))
                .map(|channel| core.channel_name(channel))
                .unwrap_or_default();
            Value::from(name)
        }
        "getCurrentLocale" => Value::from_serialize(core.current_locale().map(Locale::to_array)),
        "getRequestedLocale" => Value::from_serialize(core.requested_locale()),
        "getRequestedLocaleCode" => {
            let (key,): (Option<&str>,) = from_args(args)?;
            Value::from(core.requested_locale_code_for(key.unwrap_or("locale")))
        }
        "getRequestedLocaleCodeInRequestedChannel" => Value::from(core.requested_locale_code_in_requested_channel()),
        "getAllLocales" => {
            Value::from_serialize(core.all_locales().into_iter().map(Locale::to_array).collect::<Vec<_>>())
        }
        "getDefaultLocaleCodeFromDefaultChannel" => {
            let code = core
                .default_channel()
                .and_then(|channel| core.channel_default_locale(channel))
                .map(|locale| locale.code.clone());
            Value::from_serialize(code)
        }
        "getAllCurrencies" => Value::from_serialize(core.all_currencies()),
        "getBaseCurrency" => Value::from_serialize(core.base_currency()),
        "getBaseCurrencyCode" => Value::from_serialize(core.base_currency().map(|currency| &currency.code)),
        "getChannelBaseCurrency" => Value::from_serialize(core.channel_base_currency_of_current()),
        "getChannelBaseCurrencyCode" => {
            Value::from_serialize(core.channel_base_currency_of_current().map(|currency| &currency.code))
        }
        "getCurrentCurrency" => Value::from_serialize(core.current_currency()),
        "getCurrentCurrencyCode" => Value::from_serialize(core.current_currency().map(|currency| &currency.code)),
        "getContactEmailDetails" => {
            let contact = core.contact_email_details();
            Value::from_serialize(serde_json::json!({ "name": contact.name, "email": contact.email }))
        }
        "currencySymbol" => {
            let (code,): (&str,) = from_args(args)?;
            Value::from(match core.currency_by_code(code) {
                Some(currency) => core::currency_formatter::currency_symbol(currency),
                None => core::currency_formatter::locale_currency_symbol(code),
            })
        }
        "formatBasePrice" => {
            let (price,): (Value,) = from_args(args)?;
            Value::from(core.format_base_price(Some(number(&price))))
        }
        "formatPrice" => {
            let (price, currency): (Value, Option<&str>) = from_args(args)?;
            Value::from(core.format_price(Some(number(&price)), currency))
        }
        "currency" => {
            let (amount,): (Value,) = from_args(args)?;
            Value::from(core.currency_now(number(&amount)))
        }
        "convertPrice" => {
            let (amount, currency): (Value, Option<&str>) = from_args(args)?;
            Value::from(core.convert_price_now(number(&amount), currency))
        }
        "formatDate" => {
            let (date, format): (Option<Value>, Option<&str>) = from_args(args)?;
            let date = date
                .filter(|date| !date.is_none() && !date.is_undefined())
                .map(|date| date.to_string());
            Value::from(format_date(core, date.as_deref(), format))
        }
        "getAdminEmailDetails" => {
            let admin = core.admin_email_details();
            Value::from_serialize(serde_json::json!({ "name": admin.name, "email": admin.email }))
        }
        "isCountryRequired" => required(core, "customer.address.requirements.country"),
        "isStateRequired" => required(core, "customer.address.requirements.state"),
        "isPostCodeRequired" => required(core, "customer.address.requirements.postcode"),
        "countryName" => {
            let (code,): (Option<&str>,) = from_args(args)?;
            super::countries::country_name(core, code.unwrap_or_default())?
        }
        "version" => Value::from(crate::support::core::VERSION),
        "getMaxUploadSize" => Value::from(core.max_upload_size()),
        "countries" | "groupedStatesByCountries" | "getGuestCustomerGroup" => match core.view_data(method) {
            Some(data) => Value::from_serialize(data),
            None => {
                return Err(Error::new(
                    ErrorKind::InvalidOperation,
                    format!("core()->{method}() needs the handler to load it for views first"),
                ));
            }
        },
        _ => {
            return Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("core()->{method}() is not ported yet"),
            ));
        }
    };

    Ok(value)
}

/// `isCountryRequired()` and its kin: `(bool) getConfigData($field)`.
fn required(core: &Core, field: &str) -> Value {
    Value::from(core::config::is_truthy(&core.config_data(field)))
}

fn channel(core: &Core, channel: Option<&crate::models::core::Channel>) -> Value {
    channel.map_or(Value::from(()), |channel| super::channel::channel_value(core, channel))
}

/// A channel as Blade reads it: its attributes, its translated `name`, its `locales` and its
/// `default_locale`.
pub(crate) fn channel_json(core: &Core, channel: &Channel) -> serde_json::Value {
    let mut value = serde_json::to_value(channel).unwrap_or_default();

    if let Some(attributes) = value.as_object_mut() {
        attributes.insert("name".to_owned(), core.channel_name(channel).into());
        attributes.insert(
            "locales".to_owned(),
            serde_json::to_value(core.channel_locales(channel)).unwrap_or_default(),
        );
        attributes.insert(
            "default_locale".to_owned(),
            serde_json::to_value(core.channel_default_locale(channel)).unwrap_or_default(),
        );
    }

    value
}

/// A price as PHP casts it to a float: numbers as they are, numeric strings parsed, anything else
/// zero.
fn number(value: &Value) -> f64 {
    if let Ok(number) = f64::try_from(value.clone()) {
        return number;
    }

    value
        .as_str()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or_default()
}

/// `formatDate($date, $format)`: the date, now when none, in the current channel's timezone, in
/// PHP's `date()` format.
pub(crate) fn format_date(core: &Core, date: Option<&str>, format: Option<&str>) -> String {
    let date = match date {
        Some(date) => match php::parse_date(date) {
            Some(date) => date,
            None => return String::new(),
        },
        None => php::now(),
    };

    let timezone = core
        .current_channel()
        .and_then(|channel| channel.timezone.clone())
        .filter(|timezone| !timezone.is_empty())
        .unwrap_or_else(php::timezone);

    let date = date.in_tz(&timezone).unwrap_or(date);

    php::date(format.unwrap_or("d-m-Y H:i:s"), &date)
}
