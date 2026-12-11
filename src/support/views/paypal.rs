//! `app(\Webkul\Paypal\Payment\Standard::class)` in `paypal::standard-redirect`: the redirect
//! page's PayPal URL and form fields, which the controller works out for the request's cart
//! before the page renders.

use std::sync::Arc;

use minijinja::value::{Object, Value};
use minijinja::{Error, ErrorKind, State};
use serde_json::Map;

const STANDARD_FORM_KEY: &str = "paypal_standard_form";

/// Keeps the PayPal URL and the form fields for the request's redirect page.
pub fn set_standard_form(paypal_url: String, form_fields: Map<String, serde_json::Value>) {
    laravel::context::add_hidden(
        STANDARD_FORM_KEY,
        serde_json::json!({ "url": paypal_url, "fields": form_fields }),
    );
}

/// The template's `paypalStandard`.
#[derive(Debug)]
pub struct PaypalStandard;

impl Object for PaypalStandard {
    fn call_method(self: &Arc<Self>, _state: &State, method: &str, _args: &[Value]) -> Result<Value, Error> {
        let form = laravel::context::get_hidden::<serde_json::Value>(STANDARD_FORM_KEY).ok_or_else(|| {
            Error::new(
                ErrorKind::InvalidOperation,
                "the PayPal Standard form was not prepared for this request",
            )
        })?;

        match method {
            "getPaypalUrl" => Ok(Value::from_serialize(&form["url"])),
            "getFormFields" => Ok(Value::from_serialize(&form["fields"])),
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("Standard has no method {method}"),
            )),
        }
    }
}
