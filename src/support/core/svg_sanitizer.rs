//! Port of `enshrined\svgSanitize\Sanitizer`, the library `Webkul\Core\Traits\Sanitizer` cleans
//! uploaded SVGs with: the document is parsed as XML, and every tag, attribute and node outside
//! the library's allow lists, every unsafe link and (with remote references removed) every remote
//! reference is dropped before the document is written back.
//!
//! The library's `use` element reference resolver (which drops `use` elements that recurse or
//! exceed its nesting and threshold limits) is not ported; a `use` pointing anywhere but a local
//! fragment is still removed.

use std::sync::LazyLock;

use regex::Regex;
use xmlparser::{ElementEnd, Token, Tokenizer};

/// `AllowedTags::getTags()`, lowercased.
const ALLOWED_TAGS: &[&str] = &[
    "a",
    "font",
    "image",
    "style",
    "svg",
    "altglyph",
    "altglyphdef",
    "altglyphitem",
    "animatecolor",
    "animatemotion",
    "animatetransform",
    "circle",
    "clippath",
    "defs",
    "desc",
    "ellipse",
    "filter",
    "g",
    "glyph",
    "glyphref",
    "hkern",
    "line",
    "lineargradient",
    "marker",
    "mask",
    "metadata",
    "mpath",
    "path",
    "pattern",
    "polygon",
    "polyline",
    "radialgradient",
    "rect",
    "stop",
    "switch",
    "symbol",
    "text",
    "textpath",
    "title",
    "tref",
    "tspan",
    "use",
    "view",
    "vkern",
    "feblend",
    "fecolormatrix",
    "fecomponenttransfer",
    "fecomposite",
    "feconvolvematrix",
    "fediffuselighting",
    "fedisplacementmap",
    "fedistantlight",
    "feflood",
    "fefunca",
    "fefuncb",
    "fefuncg",
    "fefuncr",
    "fegaussianblur",
    "femerge",
    "femergenode",
    "femorphology",
    "feoffset",
    "fepointlight",
    "fespecularlighting",
    "fespotlight",
    "fetile",
    "feturbulence",
    "#text",
];

/// `AllowedAttributes::getAttributes()`, lowercased.
const ALLOWED_ATTRIBUTES: &[&str] = &[
    "about",
    "accept",
    "action",
    "align",
    "alt",
    "autocomplete",
    "background",
    "bgcolor",
    "border",
    "cellpadding",
    "cellspacing",
    "checked",
    "cite",
    "class",
    "clear",
    "color",
    "cols",
    "colspan",
    "coords",
    "crossorigin",
    "datetime",
    "default",
    "dir",
    "disabled",
    "download",
    "enctype",
    "encoding",
    "face",
    "for",
    "headers",
    "height",
    "hidden",
    "high",
    "href",
    "hreflang",
    "id",
    "integrity",
    "ismap",
    "label",
    "lang",
    "list",
    "loop",
    "low",
    "max",
    "maxlength",
    "media",
    "method",
    "min",
    "multiple",
    "name",
    "noshade",
    "novalidate",
    "nowrap",
    "open",
    "optimum",
    "pattern",
    "placeholder",
    "poster",
    "preload",
    "pubdate",
    "radiogroup",
    "readonly",
    "rel",
    "required",
    "rev",
    "reversed",
    "role",
    "rows",
    "rowspan",
    "spellcheck",
    "scope",
    "selected",
    "shape",
    "size",
    "sizes",
    "span",
    "srclang",
    "start",
    "src",
    "srcset",
    "step",
    "style",
    "summary",
    "tabindex",
    "title",
    "type",
    "usemap",
    "valign",
    "value",
    "version",
    "width",
    "xmlns",
    "accent-height",
    "accumulate",
    "additivive",
    "alignment-baseline",
    "ascent",
    "attributename",
    "attributetype",
    "azimuth",
    "basefrequency",
    "baseline-shift",
    "begin",
    "bias",
    "by",
    "clip",
    "clip-path",
    "clip-rule",
    "color-interpolation",
    "color-interpolation-filters",
    "color-profile",
    "color-rendering",
    "cx",
    "cy",
    "d",
    "dx",
    "dy",
    "diffuseconstant",
    "direction",
    "display",
    "divisor",
    "dominant-baseline",
    "dur",
    "edgemode",
    "elevation",
    "end",
    "fill",
    "fill-opacity",
    "fill-rule",
    "filter",
    "filterunits",
    "flood-color",
    "flood-opacity",
    "font-family",
    "font-size",
    "font-size-adjust",
    "font-stretch",
    "font-style",
    "font-variant",
    "font-weight",
    "fx",
    "fy",
    "g1",
    "g2",
    "glyph-name",
    "glyphref",
    "gradientunits",
    "gradienttransform",
    "image-rendering",
    "in",
    "in2",
    "k",
    "k1",
    "k2",
    "k3",
    "k4",
    "kerning",
    "keypoints",
    "keysplines",
    "keytimes",
    "lengthadjust",
    "letter-spacing",
    "kernelmatrix",
    "kernelunitlength",
    "lighting-color",
    "local",
    "marker-end",
    "marker-mid",
    "marker-start",
    "markerheight",
    "markerunits",
    "markerwidth",
    "maskcontentunits",
    "maskunits",
    "mask",
    "mode",
    "numoctaves",
    "offset",
    "operator",
    "opacity",
    "order",
    "orient",
    "orientation",
    "origin",
    "overflow",
    "paint-order",
    "path",
    "pathlength",
    "patterncontentunits",
    "patterntransform",
    "patternunits",
    "points",
    "preservealpha",
    "preserveaspectratio",
    "r",
    "rx",
    "ry",
    "radius",
    "refx",
    "refy",
    "repeatcount",
    "repeatdur",
    "restart",
    "result",
    "rotate",
    "scale",
    "seed",
    "shape-rendering",
    "specularconstant",
    "specularexponent",
    "spreadmethod",
    "stddeviation",
    "stitchtiles",
    "stop-color",
    "stop-opacity",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke",
    "stroke-width",
    "surfacescale",
    "targetx",
    "targety",
    "transform",
    "text-anchor",
    "text-decoration",
    "text-rendering",
    "textlength",
    "u1",
    "u2",
    "unicode",
    "values",
    "viewbox",
    "visibility",
    "vector-effect",
    "vert-adv-y",
    "vert-origin-x",
    "vert-origin-y",
    "word-spacing",
    "wrap",
    "writing-mode",
    "xchannelselector",
    "ychannelselector",
    "x",
    "x1",
    "x2",
    "y",
    "y1",
    "y2",
    "z",
    "zoomandpan",
    "accent",
    "accentunder",
    "bevelled",
    "close",
    "columnsalign",
    "columnlines",
    "columnspan",
    "denomalign",
    "depth",
    "displaystyle",
    "fence",
    "frame",
    "largeop",
    "length",
    "linethickness",
    "lspace",
    "lquote",
    "mathbackground",
    "mathcolor",
    "mathsize",
    "mathvariant",
    "maxsize",
    "minsize",
    "movablelimits",
    "notation",
    "numalign",
    "rowalign",
    "rowlines",
    "rowspacing",
    "rspace",
    "rquote",
    "scriptlevel",
    "scriptminsize",
    "scriptsizemultiplier",
    "selection",
    "separator",
    "separators",
    "slope",
    "stretchy",
    "subscriptshift",
    "supscriptshift",
    "symmetric",
    "voffset",
    "xlink:href",
    "xml:id",
    "xlink:title",
    "xml:space",
    "xmlns:xlink",
];

/// The parsed document: its declaration and root nodes.
struct Document {
    declaration: Option<String>,
    nodes: Vec<Node>,
}

enum Node {
    Element(Element),
    Text(String),
    Other(String),
}

struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

/// The sanitizer, configured as Bagisto uses it (`removeRemoteReferences(true)`).
#[derive(Default)]
pub struct SvgSanitizer {
    issues: Vec<String>,
}

impl SvgSanitizer {
    /// `getXmlIssues()`.
    pub fn issues(&self) -> &[String] {
        &self.issues
    }

    /// `sanitize($dirty)`: the cleaned document, or `None` when it cannot be parsed (with the
    /// parse issues kept). Empty input gives an empty string.
    pub fn sanitize(&mut self, dirty: &str) -> Option<String> {
        self.issues.clear();

        if dirty.is_empty() || dirty == "0" {
            return Some(String::new());
        }

        static PHP_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<\?(=|php)(.+?)\?>").expect("valid"));
        let mut dirty = dirty.to_owned();
        while PHP_TAG.is_match(&dirty) {
            dirty = PHP_TAG.replace_all(&dirty, "").into_owned();
        }

        let dirty = remove_doctype(&dirty);

        let mut document = match parse(&dirty) {
            Ok(document) => document,
            Err(issue) => {
                self.issues.push(issue);
                return None;
            }
        };

        self.clean(&mut document.nodes);

        Some(serialize(&document))
    }

    /// `startClean($elements)`.
    fn clean(&mut self, nodes: &mut Vec<Node>) {
        let mut index = nodes.len();
        while index > 0 {
            index -= 1;

            match &mut nodes[index] {
                Node::Element(element) => {
                    let tag = element.name.to_lowercase();

                    if !ALLOWED_TAGS.contains(&tag.as_str()) {
                        self.issues.push(format!("Suspicious tag '{}'", element.name));
                        nodes.remove(index);
                        continue;
                    }

                    if tag == "style" {
                        for child in &mut element.children {
                            if let Node::Text(text) = child {
                                *text = strip_remote_css_references(text);
                            }
                        }
                    }

                    self.clean_attributes(element);

                    if tag == "use" && is_use_tag_dirty(element) {
                        self.issues.push(format!("Suspicious '{}'", element.name));
                        nodes.remove(index);
                        continue;
                    }

                    if tag == "font"
                        && element
                            .attributes
                            .iter()
                            .any(|(name, _)| matches!(name.to_lowercase().as_str(), "face" | "color" | "size"))
                    {
                        self.issues.push(format!("Suspicious tag '{}'", element.name));
                        nodes.remove(index);
                        continue;
                    }

                    self.clean(&mut element.children);
                }
                Node::Text(_) => {}
                Node::Other(name) => {
                    self.issues.push(format!("Suspicious node '{name}'"));
                    nodes.remove(index);
                }
            }
        }
    }

    /// `cleanHrefs`, `cleanXlinkHrefs` and `cleanAttributesOnWhitelist`.
    fn clean_attributes(&mut self, element: &mut Element) {
        let mut index = element.attributes.len();
        while index > 0 {
            index -= 1;

            let (name, value) = &element.attributes[index];
            let lower = name.to_lowercase();

            if lower == "xmlns" || lower.starts_with("xmlns:") {
                continue;
            }

            if !ALLOWED_ATTRIBUTES.contains(&lower.as_str())
                && !lower.starts_with("aria-")
                && !lower.starts_with("data-")
            {
                self.issues.push(format!("Suspicious attribute '{name}'"));
                element.attributes.remove(index);
                continue;
            }

            if lower.contains("href") && !is_href_safe_value(value) {
                self.issues.push("Suspicious attribute 'href'".to_owned());
                element.attributes.remove(index);
                continue;
            }

            let mut remote = has_remote_reference(value) || is_remote_url(value);
            if !remote && lower == "style" {
                let normalized = normalize_css(value);
                remote = strip_remote_css_tokens(&normalized) != normalized;
            }

            if remote {
                self.issues.push(format!("Suspicious attribute '{name}'"));
                element.attributes.remove(index);
                continue;
            }

            if lower == "href" && name != "href" {
                element.attributes[index].0 = lower;
            }
        }
    }
}

/// `isUseTagDirty($element)`: a `use` linking anything but a fragment of this document.
fn is_use_tag_dirty(element: &Element) -> bool {
    element
        .attributes
        .iter()
        .find(|(name, _)| name == "href" || name == "xlink:href")
        .is_some_and(|(_, href)| !href.is_empty() && !href.starts_with('#'))
}

/// `isHrefSafeValue($value)`.
fn is_href_safe_value(value: &str) -> bool {
    if value.is_empty() || value == "0" {
        return true;
    }

    const SAFE_PREFIXES: [&str; 14] = [
        "#",
        "/",
        "https://",
        "http://",
        "data:image/png",
        "data:image/gif",
        "data:image/jpg",
        "data:image/jpe",
        "data:image/pjp",
        "data:img/png",
        "data:img/gif",
        "data:img/jpg",
        "data:img/jpe",
        "data:img/pjp",
    ];

    SAFE_PREFIXES.iter().any(|prefix| value.starts_with(prefix))
}

/// `removeNonPrintableCharacters($value)`.
fn remove_non_printable_characters(value: &str) -> String {
    value
        .chars()
        .filter(|c| (' '..='~').contains(c))
        .collect::<String>()
        .trim()
        .to_owned()
}

/// `hasRemoteReference($value)`.
fn has_remote_reference(value: &str) -> bool {
    static URL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)url\(\s*['"]?\s*((?:https?|ftp|file):)?//"#).expect("valid"));
    static IMPORT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)@import\s+(?:url\(\s*)?['"]?\s*((?:https?|ftp|file):)?//"#).expect("valid"));

    let value = remove_non_printable_characters(value);

    URL.is_match(&value) || IMPORT.is_match(&value)
}

/// `isRemoteUrl($value)`.
fn is_remote_url(value: &str) -> bool {
    static REMOTE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^\s*(?:(?:https?|ftp|file):)?//").expect("valid"));

    REMOTE.is_match(&remove_non_printable_characters(value))
}

/// `stripRemoteCssReferences($css)`.
fn strip_remote_css_references(css: &str) -> String {
    let normalized = normalize_css(css);
    let stripped = strip_remote_css_tokens(&normalized);

    if stripped != normalized && normalized != css {
        return stripped;
    }

    strip_remote_css_tokens(css)
}

/// `stripRemoteCssTokens($css)`.
fn strip_remote_css_tokens(css: &str) -> String {
    static URL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)url\(\s*['"]?\s*(?:(?:https?|ftp|file):)?//[^)}\r\n]*\)?"#).expect("valid"));
    static IMPORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)@import\b[^;]*;?").expect("valid"));
    static IMAGE_SET: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)(?:-webkit-)?image-set\s*\([^)}\r\n]*['"]\s*(?:(?:https?|ftp|file):)?//[^)}\r\n]*\)?"#)
            .expect("valid")
    });

    let css = URL.replace_all(css, "");
    let css = IMPORT.replace_all(&css, "");

    IMAGE_SET.replace_all(&css, "").into_owned()
}

/// `normalizeCss($css)`: CSS escapes decoded and comments blanked.
fn normalize_css(css: &str) -> String {
    static ESCAPE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)\\([0-9A-Fa-f]{1,6})[ \t\r\n\x0C]?|\\(.)").expect("valid"));
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").expect("valid"));

    let decoded = ESCAPE.replace_all(css, |captures: &regex::Captures<'_>| match captures.get(1) {
        Some(hex) => u32::from_str_radix(hex.as_str(), 16)
            .ok()
            .filter(|codepoint| *codepoint != 0)
            .and_then(char::from_u32)
            .unwrap_or('\u{FFFD}')
            .to_string(),
        None => captures[2].to_owned(),
    });

    COMMENT.replace_all(&decoded, " ").into_owned()
}

/// `removeDoctype($dirty)`: drop every document type declaration, internal subset included.
fn remove_doctype(dirty: &str) -> String {
    let lower = dirty.to_ascii_lowercase();
    let bytes = dirty.as_bytes();
    let mut output = String::new();
    let mut offset = 0;

    while let Some(found) = lower[offset..].find("<!doctype") {
        let start = offset + found;
        output.push_str(&dirty[offset..start]);

        let mut i = start + "<!doctype".len();
        let mut depth = 0usize;
        while i < bytes.len() {
            match bytes[i] {
                b'<' if dirty[i..].starts_with("<!--") => match dirty[i + 4..].find("-->") {
                    Some(end) => i = i + 4 + end + 2,
                    None => i = bytes.len(),
                },
                quote @ (b'"' | b'\'') => match dirty[i + 1..].find(quote as char) {
                    Some(end) => i = i + 1 + end,
                    None => i = bytes.len(),
                },
                b'[' => depth += 1,
                b']' => depth = depth.saturating_sub(1),
                b'>' if depth == 0 => {
                    i += 1;
                    break;
                }
                _ => {}
            }
            i += 1;
        }

        offset = i.min(bytes.len());
    }

    output.push_str(&dirty[offset..]);
    output
}

/// `DOMDocument::loadXML($dirty)` with blank text dropped (`preserveWhiteSpace = false`): a
/// well-formed document, or the first issue that keeps it from being one.
fn parse(text: &str) -> Result<Document, String> {
    let mut declaration = None;
    let mut roots: Vec<Node> = Vec::new();
    let mut stack: Vec<Element> = Vec::new();
    let mut seen_root = false;

    for token in Tokenizer::from(text) {
        let token = token.map_err(|error| error.to_string())?;

        match token {
            Token::Declaration {
                version,
                encoding,
                standalone,
                ..
            } => {
                let mut text = format!("<?xml version=\"{}\"", version.as_str());
                if let Some(encoding) = encoding {
                    text.push_str(&format!(" encoding=\"{}\"", encoding.as_str()));
                }
                if let Some(standalone) = standalone {
                    text.push_str(&format!(" standalone=\"{}\"", if standalone { "yes" } else { "no" }));
                }
                text.push_str("?>");
                declaration = Some(text);
            }
            Token::ElementStart { prefix, local, .. } => {
                if stack.is_empty() && seen_root {
                    return Err("Extra content at the end of the document".to_owned());
                }
                stack.push(Element {
                    name: qualified(prefix.as_str(), local.as_str()),
                    attributes: Vec::new(),
                    children: Vec::new(),
                });
            }
            Token::Attribute {
                prefix, local, value, ..
            } => {
                let element = stack.last_mut().ok_or("Attribute outside an element")?;
                let name = qualified(prefix.as_str(), local.as_str());
                if element.attributes.iter().any(|(existing, _)| *existing == name) {
                    return Err(format!("Attribute {name} redefined"));
                }
                element.attributes.push((name, unescape(value.as_str())?));
            }
            Token::ElementEnd { end, .. } => match end {
                ElementEnd::Open => {}
                ElementEnd::Empty => close(&mut stack, &mut roots, &mut seen_root),
                ElementEnd::Close(prefix, local) => {
                    let name = qualified(prefix.as_str(), local.as_str());
                    match stack.last() {
                        Some(open) if open.name == name => close(&mut stack, &mut roots, &mut seen_root),
                        Some(open) => {
                            return Err(format!("Opening and ending tag mismatch: {} and {name}", open.name));
                        }
                        None => return Err(format!("Unexpected end tag : {name}")),
                    }
                }
            },
            Token::Text { text } => {
                let text = unescape(text.as_str())?;
                match stack.last_mut() {
                    Some(element) if !text.trim().is_empty() => element.children.push(Node::Text(text)),
                    Some(_) => {}
                    None if text.trim().is_empty() => {}
                    None => return Err("Start tag expected, '<' not found".to_owned()),
                }
            }
            Token::Cdata { text, .. } => {
                if let Some(element) = stack.last_mut() {
                    element.children.push(Node::Text(text.as_str().to_owned()));
                }
            }
            Token::Comment { .. } => push_other(&mut stack, &mut roots, "#comment"),
            Token::ProcessingInstruction { target, .. } => push_other(&mut stack, &mut roots, target.as_str()),
            Token::DtdStart { .. }
            | Token::EmptyDtd { .. }
            | Token::EntityDeclaration { .. }
            | Token::DtdEnd { .. } => {}
        }
    }

    if let Some(open) = stack.last() {
        return Err(format!("Premature end of data in tag {}", open.name));
    }

    if !seen_root {
        return Err("Start tag expected, '<' not found".to_owned());
    }

    Ok(Document {
        declaration,
        nodes: roots,
    })
}

fn close(stack: &mut Vec<Element>, roots: &mut Vec<Node>, seen_root: &mut bool) {
    let Some(element) = stack.pop() else {
        return;
    };

    match stack.last_mut() {
        Some(parent) => parent.children.push(Node::Element(element)),
        None => {
            *seen_root = true;
            roots.push(Node::Element(element));
        }
    }
}

fn push_other(stack: &mut [Element], roots: &mut Vec<Node>, name: &str) {
    let node = Node::Other(name.to_owned());

    match stack.last_mut() {
        Some(parent) => parent.children.push(node),
        None => roots.push(node),
    }
}

fn qualified(prefix: &str, local: &str) -> String {
    if prefix.is_empty() {
        local.to_owned()
    } else {
        format!("{prefix}:{local}")
    }
}

/// Character and predefined entity references resolved; any other `&` is an error, as libxml
/// reports it.
fn unescape(text: &str) -> Result<String, String> {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(at) = rest.find('&') {
        output.push_str(&rest[..at]);
        rest = &rest[at + 1..];

        let end = rest.find(';').ok_or("xmlParseEntityRef: no name")?;
        let reference = &rest[..end];

        let resolved = match reference {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ if reference.starts_with("#x") => u32::from_str_radix(&reference[2..], 16)
                .ok()
                .and_then(char::from_u32)
                .ok_or("xmlParseCharRef: invalid xmlChar value")?,
            _ if reference.starts_with('#') => reference[1..]
                .parse::<u32>()
                .ok()
                .and_then(char::from_u32)
                .ok_or("xmlParseCharRef: invalid xmlChar value")?,
            _ if !reference.is_empty() && reference.chars().all(|c| c.is_alphanumeric() || "_-.:".contains(c)) => {
                return Err(format!("Entity '{reference}' not defined"));
            }
            _ => return Err("xmlParseEntityRef: no name".to_owned()),
        };

        output.push(resolved);
        rest = &rest[end + 1..];
    }

    output.push_str(rest);
    Ok(output)
}

/// `DOMDocument::saveXML($document, LIBXML_NOEMPTYTAG)` with `formatOutput`: the declaration,
/// then the nodes, an element holding only elements laying them out one per indented line.
fn serialize(document: &Document) -> String {
    let mut output = document
        .declaration
        .clone()
        .unwrap_or_else(|| "<?xml version=\"1.0\"?>".to_owned());
    output.push('\n');

    for node in &document.nodes {
        write_node(&mut output, node, 0, true);
        output.push('\n');
    }

    output
}

fn write_node(output: &mut String, node: &Node, depth: usize, format: bool) {
    match node {
        Node::Text(text) => output.push_str(&escape_text(text)),
        Node::Other(_) => {}
        Node::Element(element) => {
            output.push('<');
            output.push_str(&element.name);
            for (name, value) in &element.attributes {
                output.push_str(&format!(" {name}=\"{}\"", escape_attribute(value)));
            }
            output.push('>');

            let block = format && element.children.iter().all(|child| matches!(child, Node::Element(_)));

            for child in &element.children {
                if block {
                    output.push('\n');
                    output.push_str(&"  ".repeat(depth + 1));
                }
                write_node(output, child, depth + 1, block);
            }

            if block && !element.children.is_empty() {
                output.push('\n');
                output.push_str(&"  ".repeat(depth));
            }

            output.push_str(&format!("</{}>", element.name));
        }
    }
}

fn escape_text(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn escape_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
        .replace('\t', "&#9;")
}
