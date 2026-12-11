//! Port of `Webkul\Core\Traits\PDFHandler`: HTML rendered as an A4 portrait PDF with dompdf's API
//! (`laravel-pdf`), downloaded or returned as bytes.
//!
//! PHP renders right-to-left locales with mPDF and first reshapes Arabic and Persian text with
//! ArPHP, since dompdf neither shapes nor reorders it. The `laravel-pdf` engine shapes Arabic
//! script and reorders bidirectional text itself, so every locale goes through it as written.

use std::path::{Component, Path};
use std::sync::LazyLock;

use laravel::http::Response;
use laravel_pdf::dompdf::Pdf;
use regex::Regex;

/// `downloadPDF($html, $fileName)`: the PDF as a download named `{$fileName}.pdf`, a random name
/// when none is given.
pub fn download_pdf(html: &str, file_name: Option<&str>) -> laravel::Result<Response> {
    let file_name = file_name.map_or_else(|| laravel::str::random(32), str::to_owned);

    pdf(html).download(&format!("{file_name}.pdf"))
}

/// `generatePdf($html)`: the PDF's bytes.
pub fn generate_pdf(html: &str) -> laravel::Result<Vec<u8>> {
    pdf(html).output()
}

/// `Pdf::loadHTML($html)->setPaper('A4', 'portrait')`, with the fonts the HTML's `@font-face`
/// rules name, which dompdf loads itself.
fn pdf(html: &str) -> Pdf {
    font_faces(html).into_iter().fold(
        Pdf::load_html(html).set_paper("a4", "portrait"),
        |pdf, (family, bytes)| pdf.with_font(family, bytes),
    )
}

static FONT_FACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)@font-face\s*\{([^}]*)\}").expect("valid regex"));
static FONT_SRC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"src:\s*url\(\s*['"]?([^'")]+?)['"]?\s*\)"#).expect("valid regex"));
static FONT_FAMILY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"font-family:\s*['"]?([^;'"]+?)['"]?\s*;"#).expect("valid regex"));

/// The family and the bytes of each `@font-face` whose `src` is one of the application's public
/// files (`asset('fonts/...')`); dompdf would also download fonts that aren't, which this skips.
fn font_faces(html: &str) -> Vec<(String, Vec<u8>)> {
    FONT_FACE
        .captures_iter(html)
        .filter_map(|rule| {
            let rule = &rule[1];
            let src = FONT_SRC.captures(rule)?;
            let family = FONT_FAMILY.captures(rule)?;
            let bytes = public_file(&src[1])?;

            Some((family[1].trim().to_owned(), bytes))
        })
        .collect()
}

/// The contents of a file under `public/`, named by its `asset()` URL (on whichever host the
/// request was made to) or by a path.
fn public_file(src: &str) -> Option<Vec<u8>> {
    let path = match src.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("", |start| &rest[start..]),
        None => src,
    };
    let path = Path::new(
        path.split(['?', '#'])
            .next()
            .unwrap_or_default()
            .trim_start_matches('/'),
    );

    if !path
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
    {
        return None;
    }

    std::fs::read(laravel::config().app.base_path.join("public").join(path)).ok()
}
