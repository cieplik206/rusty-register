//! Port of `Webkul\Core\SystemConfig\DependsCondition`: the `depends` a configuration field
//! declares, as `sibling:value[,value...]`.

use serde_json::Value;

use super::config::display;

/// The spellings a boolean condition may be written with, against what a form posts for them.
pub const BOOLEAN_ALIASES: [(&str, &str); 2] = [("true", "1"), ("false", "0")];

#[derive(Debug, Clone)]
pub struct DependsCondition {
    condition: Option<String>,
}

impl DependsCondition {
    pub fn new(condition: Option<&str>) -> Self {
        Self {
            condition: condition.map(str::to_owned),
        }
    }

    /// `fieldName()`: the name of the sibling field the condition reads.
    pub fn field_name(&self) -> String {
        let condition = self.condition.as_deref().unwrap_or_default();

        condition.split(':').next().unwrap_or_default().to_owned()
    }

    /// `permits($siblingSubmitted, $siblingValue)`: whether the condition permits the field it
    /// guards; a save carrying no value for the sibling leaves it unjudged.
    pub fn permits(&self, sibling_submitted: bool, sibling_value: Option<&Value>) -> bool {
        if !self.exists() || !sibling_submitted {
            return true;
        }

        self.is_met_by(sibling_value.unwrap_or(&Value::Null))
    }

    /// `exists()`: PHP's `! empty($this->condition)`.
    fn exists(&self) -> bool {
        self.condition
            .as_deref()
            .is_some_and(|condition| !condition.is_empty() && condition != "0")
    }

    /// `isMetBy($value)`: whether the value is one the condition lists after its colon.
    fn is_met_by(&self, value: &Value) -> bool {
        let condition = self.condition.as_deref().unwrap_or_default();
        let expected = condition.split_once(':').map_or("", |(_, expected)| expected);

        let value = comparable(&display(value));

        expected.split(',').any(|candidate| comparable(candidate) == value)
    }
}

/// `comparable($value)`: the value as a string, a boolean spelling as the form posts it.
fn comparable(value: &str) -> String {
    BOOLEAN_ALIASES
        .iter()
        .find(|(alias, _)| *alias == value)
        .map_or_else(|| value.to_owned(), |(_, posted)| (*posted).to_owned())
}
