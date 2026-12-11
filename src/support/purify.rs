//! Port of `Stevebauman\Purify` (HTMLPurifier) as Bagisto configures it (`config/purify.php`), and
//! of the `clean_content` helper built on it.
//!
//! HTMLPurifier is a PHP library; markup goes through `ammonia` here, given the element and
//! attribute lists HTMLPurifier would allow for the same configuration.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::support::core::config;

/// One HTMLPurifier configuration: the settings `Purify::config([...])` merges over the default
/// set.
#[derive(Debug, Clone, Default)]
pub struct PurifyConfig {
    /// `HTML.Allowed`: `element[attribute|attribute],element`; `None` keeps HTMLPurifier's own
    /// definition of the doctype.
    pub allowed: Option<String>,
    /// `HTML.ForbiddenElements`: elements removed, their content kept.
    pub forbidden_elements: Vec<String>,
    /// `CSS.AllowedProperties`; `None` keeps HTMLPurifier's own list.
    pub allowed_css_properties: Option<Vec<String>>,
}

impl PurifyConfig {
    /// `config('purify.configs.default')`.
    pub fn default_set() -> Self {
        let set = config::get("purify.configs.default");
        let text = |key: &str| {
            set.and_then(|set| set.get(key))
                .and_then(Value::as_str)
                .map(str::to_owned)
        };

        Self {
            allowed: text("HTML.Allowed").filter(|allowed| !allowed.is_empty()),
            forbidden_elements: split_list(text("HTML.ForbiddenElements").as_deref()),
            allowed_css_properties: text("CSS.AllowedProperties")
                .filter(|properties| !properties.is_empty())
                .map(|properties| split_list(Some(&properties))),
        }
    }
}

fn split_list(list: Option<&str>) -> Vec<String> {
    list.unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The elements of HTMLPurifier's HTML 4.01 Transitional definition, with the HTML5 elements
/// Bagisto's `ExtendedHtml5Definition` adds.
const DEFINED_ELEMENTS: &[&str] = &[
    "a",
    "abbr",
    "acronym",
    "address",
    "article",
    "aside",
    "b",
    "basefont",
    "bdo",
    "big",
    "blockquote",
    "br",
    "caption",
    "center",
    "cite",
    "code",
    "col",
    "colgroup",
    "dd",
    "del",
    "details",
    "dfn",
    "dir",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "font",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "hr",
    "i",
    "img",
    "ins",
    "kbd",
    "li",
    "mark",
    "menu",
    "nav",
    "ol",
    "p",
    "pre",
    "q",
    "s",
    "samp",
    "section",
    "small",
    "span",
    "strike",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "time",
    "tr",
    "tt",
    "u",
    "ul",
    "var",
    "video",
    "source",
    "wbr",
    "button",
];

/// The attributes HTMLPurifier allows on every defined element (`Attr.EnableID` off).
const COMMON_ATTRIBUTES: &[&str] = &["class", "style", "title", "dir", "lang"];

/// The attributes HTMLPurifier defines per element.
const ELEMENT_ATTRIBUTES: &[(&str, &[&str])] = &[
    ("a", &["href", "name"]),
    (
        "img",
        &["src", "alt", "width", "height", "border", "align", "hspace", "vspace"],
    ),
    (
        "table",
        &[
            "border",
            "cellpadding",
            "cellspacing",
            "width",
            "summary",
            "align",
            "bgcolor",
            "frame",
            "rules",
        ],
    ),
    (
        "td",
        &[
            "colspan", "rowspan", "width", "height", "align", "valign", "abbr", "bgcolor", "nowrap", "scope",
        ],
    ),
    (
        "th",
        &[
            "colspan", "rowspan", "width", "height", "align", "valign", "abbr", "bgcolor", "nowrap", "scope",
        ],
    ),
    ("tr", &["align", "valign", "bgcolor"]),
    ("col", &["span", "width", "align", "valign"]),
    ("colgroup", &["span", "width", "align", "valign"]),
    ("ol", &["start", "type", "compact"]),
    ("ul", &["type", "compact"]),
    ("li", &["type", "value"]),
    ("blockquote", &["cite"]),
    ("q", &["cite"]),
    ("del", &["cite", "datetime"]),
    ("ins", &["cite", "datetime"]),
    ("font", &["color", "face", "size"]),
    ("hr", &["align", "noshade", "size", "width"]),
    ("p", &["align"]),
    ("div", &["align"]),
    ("h1", &["align"]),
    ("h2", &["align"]),
    ("h3", &["align"]),
    ("h4", &["align"]),
    ("h5", &["align"]),
    ("h6", &["align"]),
    ("caption", &["align"]),
    ("br", &["clear"]),
    ("time", &["datetime"]),
    (
        "video",
        &["src", "type", "width", "height", "poster", "preload", "controls"],
    ),
    ("source", &["src", "type"]),
    ("summary", &["open"]),
    ("button", &["type"]),
    ("img", &["data-src", "loading"]),
    ("span", &["data-custom"]),
    ("div", &["id", "data-custom"]),
];

/// HTMLPurifier's default `CSS.AllowedProperties`: the properties its CSS definition knows.
const DEFINED_CSS_PROPERTIES: &[&str] = &[
    "background",
    "background-attachment",
    "background-color",
    "background-image",
    "background-position",
    "background-repeat",
    "border",
    "border-bottom",
    "border-bottom-color",
    "border-bottom-style",
    "border-bottom-width",
    "border-collapse",
    "border-color",
    "border-left",
    "border-left-color",
    "border-left-style",
    "border-left-width",
    "border-radius",
    "border-right",
    "border-right-color",
    "border-right-style",
    "border-right-width",
    "border-spacing",
    "border-style",
    "border-top",
    "border-top-color",
    "border-top-style",
    "border-top-width",
    "border-width",
    "caption-side",
    "clear",
    "color",
    "display",
    "float",
    "font",
    "font-family",
    "font-size",
    "font-style",
    "font-variant",
    "font-weight",
    "height",
    "letter-spacing",
    "line-height",
    "list-style",
    "list-style-image",
    "list-style-position",
    "list-style-type",
    "margin",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "margin-top",
    "max-height",
    "max-width",
    "min-height",
    "min-width",
    "opacity",
    "overflow",
    "padding",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "table-layout",
    "text-align",
    "text-decoration",
    "text-indent",
    "text-transform",
    "vertical-align",
    "visibility",
    "white-space",
    "width",
    "word-spacing",
];

/// The schemes HTMLPurifier's `URI.AllowedSchemes` lets a link use.
const URL_SCHEMES: &[&str] = &["http", "https", "mailto", "ftp", "nntp", "news", "tel"];

/// `Purify::config($config)->clean($html)`.
pub fn clean_with(html: &str, config: &PurifyConfig) -> String {
    let forbidden: HashSet<&str> = config.forbidden_elements.iter().map(String::as_str).collect();

    let mut tags: HashSet<&str> = HashSet::new();
    let mut tag_attributes: HashMap<&str, HashSet<&str>> = HashMap::new();
    let mut generic: HashSet<&str> = HashSet::new();

    match &config.allowed {
        Some(allowed) => {
            for (element, attributes) in parse_allowed(allowed) {
                if forbidden.contains(element) {
                    continue;
                }
                tags.insert(element);
                tag_attributes.entry(element).or_default().extend(attributes);
            }
        }
        None => {
            tags.extend(DEFINED_ELEMENTS.iter().filter(|element| !forbidden.contains(*element)));
            generic.extend(COMMON_ATTRIBUTES);
            for (element, attributes) in ELEMENT_ATTRIBUTES {
                tag_attributes.entry(element).or_default().extend(attributes.iter());
            }
        }
    }

    let css_properties: HashSet<&str> = match &config.allowed_css_properties {
        Some(properties) => properties.iter().map(String::as_str).collect(),
        None => DEFINED_CSS_PROPERTIES.iter().copied().collect(),
    };

    let mut builder = ammonia::Builder::empty();
    builder
        .tags(tags)
        .tag_attributes(tag_attributes)
        .generic_attributes(generic)
        .clean_content_tags(["script", "style"].into_iter().collect())
        .url_schemes(URL_SCHEMES.iter().copied().collect())
        .url_relative(ammonia::UrlRelative::PassThrough)
        .link_rel(None)
        .strip_comments(true)
        .filter_style_properties(css_properties);

    builder.clean(html).to_string()
}

/// The elements and attributes of an `HTML.Allowed` list.
fn parse_allowed(allowed: &str) -> Vec<(&str, Vec<&str>)> {
    let mut elements = Vec::new();
    let mut rest = allowed;

    while !rest.trim().is_empty() {
        let rest_trimmed = rest.trim_start_matches([',', ' ', '\n', '\t']);
        let end = rest_trimmed.find([',', '[']).unwrap_or(rest_trimmed.len());
        let element = rest_trimmed[..end].trim();
        let mut attributes = Vec::new();
        let mut after = &rest_trimmed[end..];

        if let Some(open) = after.strip_prefix('[') {
            let close = open.find(']').unwrap_or(open.len());
            attributes = open[..close]
                .split('|')
                .map(str::trim)
                .filter(|attribute| !attribute.is_empty())
                .collect();
            after = open.get(close + 1..).unwrap_or_default();
        }

        if !element.is_empty() {
            elements.push((element, attributes));
        }

        rest = if after.len() == rest_trimmed.len() {
            rest_trimmed.get(1..).unwrap_or_default()
        } else {
            after
        };
    }

    elements
}

/// `Purify::clean($html)`, with the default set of `config/purify.php`.
pub fn clean(html: &str) -> String {
    clean_with(html, &PurifyConfig::default_set())
}

/// Bagisto's `clean_content($content)`: purified markup without Blade or PHP syntax.
pub fn clean_content(content: &str) -> String {
    static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        [
            r"\{\{.*?\}\}",
            r"\{!!.*?!!\}",
            r"@(php|if|else|endif|foreach|endforeach|for|endfor|while|endwhile|switch|endswitch|case|break|continue|include|extends|section|endsection|yield|push|endpush|stack|endstack)",
            r"(?s)<\?php.*?\?>",
        ]
        .into_iter()
        .map(|pattern| Regex::new(pattern).expect("the clean_content patterns compile"))
        .collect()
    });

    let mut cleaned = clean(content);

    for pattern in PATTERNS.iter() {
        cleaned = pattern.replace_all(&cleaned, "").into_owned();
    }

    cleaned
        .replace("{{", "&#123;&#123;")
        .replace("}}", "&#125;&#125;")
        .replace("{!!", "&#123;!!")
        .replace("!!}", "!!&#125;")
}
