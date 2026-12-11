//! The `Webkul\Customer` facades templates call: `Captcha::render()` and `Captcha::renderJS()`.

use minijinja::value::Value;
use minijinja::{Error, ErrorKind};

use crate::customer::captcha::Captcha;

/// `Captcha::render()`.
pub fn captcha_render() -> Result<Value, Error> {
    Captcha::new()
        .render()
        .map(Value::from_safe_string)
        .map_err(render_error)
}

/// `Captcha::renderJS()`.
pub fn captcha_render_js() -> Result<Value, Error> {
    Captcha::new()
        .render_js()
        .map(Value::from_safe_string)
        .map_err(render_error)
}

fn render_error(error: laravel::Error) -> Error {
    Error::new(ErrorKind::InvalidOperation, error.to_string())
}
