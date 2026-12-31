use laravel::http::UploadedFile;
use laravel::validation::{InputNumber, InputObject, InputValue};

/// A submitted value by its type, for rules that treat text, numbers and lists differently.
#[derive(Clone, Copy)]
pub(crate) enum Submitted<'a> {
    Null,
    Bool(bool),
    Number(&'a InputNumber),
    String(&'a str),
    File(&'a UploadedFile),
    Array(&'a [InputValue]),
    Object(&'a InputObject),
}

impl<'a> Submitted<'a> {
    pub(crate) fn of(value: &'a InputValue) -> Self {
        if let Some(flag) = value.as_bool() {
            Self::Bool(flag)
        } else if let Some(number) = value.as_number() {
            Self::Number(number)
        } else if let Some(text) = value.as_str() {
            Self::String(text)
        } else if let Some(file) = value.as_file() {
            Self::File(file)
        } else if let Some(items) = value.as_array() {
            Self::Array(items)
        } else if let Some(entries) = value.as_object() {
            Self::Object(entries)
        } else {
            Self::Null
        }
    }
}
