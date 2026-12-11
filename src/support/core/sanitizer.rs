//! Port of `Webkul\Core\Traits\Sanitizer`: cleaning uploaded SVGs in place, and spreadsheet values
//! a spreadsheet would evaluate as a formula.

use laravel::storage;
use serde_json::Value;

use super::svg_sanitizer::SvgSanitizer;

/// The leading characters that make a spreadsheet evaluate a cell as a formula.
pub const FORMULA_TRIGGERS: [char; 6] = ['=', '+', '-', '@', '|', '%'];

/// `$mimeTypes`: the types sanitized as SVG.
pub const SVG_MIME_TYPES: [&str; 2] = ["image/svg", "image/svg+xml"];

/// A user of the trait, holding the parse issues of its last refusal (`$svgSanitizeIssues`).
#[derive(Debug, Clone, Default)]
pub struct Sanitizer {
    pub svg_sanitize_issues: Vec<String>,
}

impl Sanitizer {
    pub fn new() -> Self {
        Self::default()
    }

    /// `sanitizeSVG($path, $mimeType)`: sanitize the SVG at the path on the default disk in place
    /// and report success; an SVG that cannot be read is deleted and refused, keeping its parse
    /// issues. Any other type is left alone and reported as a success.
    pub async fn sanitize_svg(&mut self, path: &str, mime_type: &str) -> laravel::Result<bool> {
        self.svg_sanitize_issues.clear();

        if !SVG_MIME_TYPES.contains(&mime_type) {
            return Ok(true);
        }

        let mut sanitizer = SvgSanitizer::default();

        let dirty = storage::get(path).await?;

        let clean = sanitizer
            .sanitize(&String::from_utf8_lossy(&dirty))
            .filter(|clean| !clean.is_empty());

        let Some(clean) = clean else {
            self.svg_sanitize_issues = sanitizer.issues().to_vec();

            storage::delete(path).await?;

            return Ok(false);
        };

        storage::put(path, clean).await?;

        Ok(true)
    }
}

/// `UploadedFile::getMimeType()`: the type the contents show, with an SVG (which carries no magic
/// bytes) recognised by its root element as fileinfo does.
pub fn mime_type(contents: &[u8]) -> String {
    if let Some(kind) = infer::get(contents) {
        return kind.mime_type().to_owned();
    }

    let text = String::from_utf8_lossy(&contents[..contents.len().min(4096)]).to_lowercase();

    if text.contains("<svg") {
        return "image/svg+xml".to_owned();
    }

    // finfo reads NUL bytes as binary data, valid UTF-8 or not.
    if !contents.contains(&0) && std::str::from_utf8(contents).is_ok() {
        "text/plain".to_owned()
    } else {
        "application/octet-stream".to_owned()
    }
}

/// `sanitizeSpreadsheetValue($value)`: prefix a value a spreadsheet would evaluate as a formula
/// with a quote, leaving every other value untouched.
pub fn sanitize_spreadsheet_value(value: Value) -> Value {
    let Value::String(text) = &value else {
        return value;
    };

    let trimmed = text.trim_start_matches([' ', '\t', '\n', '\r', '\0', '\x0B', '\x0C']);

    match trimmed.chars().next() {
        Some(first) if FORMULA_TRIGGERS.contains(&first) => Value::String(format!("'{text}")),
        _ => value,
    }
}
