//! Port of Bagisto's `clean_content()` helper (`packages/Webkul/Core/src/Http/helpers.php`): rich
//! text an admin saves, purified and stripped of template syntax.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

/// `config('purify.configs.default.HTML.Allowed')`: each allowed element with its attributes.
const ALLOWED: &[(&str, &[&str])] = &[
    ("h1", &["class", "style"]),
    ("h2", &["class", "style"]),
    ("h3", &["class", "style"]),
    ("h4", &["class", "style"]),
    ("h5", &["class", "style"]),
    ("h6", &["class", "style"]),
    ("b", &[]),
    ("u", &[]),
    ("strong", &[]),
    ("i", &[]),
    ("em", &[]),
    ("s", &[]),
    ("del", &[]),
    ("a", &["href", "title", "class", "style"]),
    ("ul", &["class", "style"]),
    ("ol", &["class", "style"]),
    ("li", &["class", "style"]),
    ("p", &["class", "style"]),
    ("br", &[]),
    ("hr", &[]),
    ("span", &["class", "style"]),
    ("img", &["width", "height", "alt", "src", "class", "style"]),
    ("blockquote", &["class", "style"]),
    ("div", &["class", "style"]),
    ("pre", &["class", "style"]),
    ("code", &["class", "style"]),
    (
        "table",
        &[
            "class",
            "style",
            "border",
            "cellpadding",
            "cellspacing",
            "width",
            "summary",
        ],
    ),
    ("thead", &["class", "style"]),
    ("tbody", &["class", "style"]),
    ("tfoot", &["class", "style"]),
    ("tr", &["class", "style"]),
    (
        "td",
        &[
            "class", "style", "colspan", "rowspan", "width", "height", "align", "valign",
        ],
    ),
    (
        "th",
        &[
            "class", "style", "colspan", "rowspan", "width", "height", "align", "valign", "scope",
        ],
    ),
    ("caption", &["class", "style"]),
    ("colgroup", &["span", "width"]),
    ("col", &["span", "width"]),
];

/// `config('purify.configs.default.CSS.AllowedProperties')`.
const CSS_PROPERTIES: &[&str] = &[
    "font",
    "font-size",
    "font-weight",
    "font-style",
    "font-family",
    "text-decoration",
    "padding",
    "padding-left",
    "padding-right",
    "padding-top",
    "padding-bottom",
    "margin",
    "margin-left",
    "margin-right",
    "margin-top",
    "margin-bottom",
    "color",
    "background-color",
    "text-align",
    "vertical-align",
    "width",
    "height",
    "border",
    "border-collapse",
    "border-spacing",
    "border-color",
    "border-style",
    "border-width",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
];

/// The template syntax `clean_content` removes after purifying.
static TEMPLATE_SYNTAX: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"\{\{.*?\}\}",
        r"\{!!.*?!!\}",
        r"@(php|if|else|endif|foreach|endforeach|for|endfor|while|endwhile|switch|endswitch|case|break|continue|include|extends|section|endsection|yield|push|endpush|stack|endstack)",
        r"(?s)<\?php.*?\?>",
    ]
    .into_iter()
    .map(|pattern| Regex::new(pattern).expect("valid pattern"))
    .collect()
});

/// `Purify::clean($content)` with Bagisto's default purifier settings: only the allowed elements,
/// attributes and style properties survive.
pub fn purify(content: &str) -> String {
    let tags: HashSet<&str> = ALLOWED.iter().map(|(tag, _)| *tag).collect();
    let attributes: HashMap<&str, HashSet<&str>> = ALLOWED
        .iter()
        .map(|(tag, attributes)| (*tag, attributes.iter().copied().collect()))
        .collect();

    ammonia::Builder::new()
        .tags(tags)
        .tag_attributes(attributes)
        .generic_attributes(HashSet::new())
        .link_rel(None)
        .filter_style_properties(CSS_PROPERTIES.iter().copied().collect())
        .clean(content)
        .to_string()
}

/// `clean_content($content)`: the purified content without Blade or PHP syntax, any braces left
/// over escaped as HTML entities.
pub fn clean_content(content: &str) -> String {
    let mut cleaned = purify(content);

    for pattern in TEMPLATE_SYNTAX.iter() {
        cleaned = pattern.replace_all(&cleaned, "").into_owned();
    }

    cleaned
        .replace("{{", "&#123;&#123;")
        .replace("}}", "&#125;&#125;")
        .replace("{!!", "&#123;!!")
        .replace("!!}", "!!&#125;")
}
