//! `preg_replace($pattern, $replacement, $subject)` in templates, as the `preg_replace` filter.

use minijinja::value::Value;

use super::display;
use crate::support::php;

/// `subject|preg_replace(pattern, replacement)`.
pub fn preg_replace(subject: Value, pattern: &str, replacement: &str) -> String {
    php::preg_replace(pattern, replacement, &display(&subject))
}
