//! Port of `Core/tests/Unit/SvgSanitizerTest.php`.

use app::support::core::sanitizer::Sanitizer;
use laravel::storage;
use laravel::testing::prelude::*;

/// A caller of the trait, holding nothing of its own.
fn svg_sanitizer() -> Sanitizer {
    Sanitizer::new()
}

/// `beforeEach`: `Storage::fake()` on the default disk.
fn fake_default_disk() -> laravel::Result<()> {
    storage::fake(&laravel::config().filesystems.default)?;
    Ok(())
}

/// `Storage::get($path)` as text.
async fn stored_text(path: &str) -> laravel::Result<String> {
    Ok(String::from_utf8_lossy(&storage::get(path).await?).into_owned())
}

// ============================================================================
// Sanitizing A Readable File
// ============================================================================

#[laravel::test]
async fn should_sanitize_a_readable_svg_in_place_and_report_success(_app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    storage::put("uploads/logo.svg", "<svg><rect/></svg>").await?;

    assert!(
        svg_sanitizer()
            .sanitize_svg("uploads/logo.svg", "image/svg+xml")
            .await?
    );
    assert!(storage::exists("uploads/logo.svg").await?);
    assert!(stored_text("uploads/logo.svg").await?.contains("<svg"));
    Ok(())
}

#[laravel::test]
async fn should_strip_a_script_out_of_a_readable_svg(_app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    storage::put("uploads/evil.svg", "<svg><script>alert(1)</script><rect/></svg>").await?;

    assert!(
        svg_sanitizer()
            .sanitize_svg("uploads/evil.svg", "image/svg+xml")
            .await?
    );
    assert!(!stored_text("uploads/evil.svg").await?.contains("script"));
    Ok(())
}

// ============================================================================
// Refusing A File That Cannot Be Read
// ============================================================================

async fn refuses_an_unreadable_svg(svg: &str) -> laravel::Result<()> {
    fake_default_disk()?;

    storage::put("uploads/broken.svg", svg.to_owned()).await?;

    assert!(
        !svg_sanitizer()
            .sanitize_svg("uploads/broken.svg", "image/svg+xml")
            .await?
    );
    assert!(!storage::exists("uploads/broken.svg").await?);
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_svg_that_cannot_be_read_and_leave_no_file_behind__dataset_unescaped_ampersand(
    _app: Application,
) -> laravel::Result<()> {
    refuses_an_unreadable_svg("<svg><text>a & b</text></svg>").await
}

#[laravel::test]
async fn should_refuse_an_svg_that_cannot_be_read_and_leave_no_file_behind__dataset_unclosed_tag(
    _app: Application,
) -> laravel::Result<()> {
    refuses_an_unreadable_svg("<svg><rect></svg>").await
}

#[laravel::test]
async fn should_refuse_an_svg_that_cannot_be_read_and_leave_no_file_behind__dataset_truncated_file(
    _app: Application,
) -> laravel::Result<()> {
    refuses_an_unreadable_svg("<svg><rect wid").await
}

#[laravel::test]
async fn should_refuse_an_svg_that_cannot_be_read_and_leave_no_file_behind__dataset_empty_file(
    _app: Application,
) -> laravel::Result<()> {
    refuses_an_unreadable_svg("").await
}

#[laravel::test]
async fn should_expose_the_parse_issues_behind_a_refusal(_app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    let mut sanitizer = svg_sanitizer();

    storage::put("uploads/broken.svg", "<svg><rect></svg>").await?;

    sanitizer.sanitize_svg("uploads/broken.svg", "image/svg+xml").await?;

    assert!(!sanitizer.svg_sanitize_issues.is_empty());
    Ok(())
}

#[laravel::test]
async fn should_forget_the_parse_issues_of_an_earlier_refusal_once_a_file_sanitizes(
    _app: Application,
) -> laravel::Result<()> {
    fake_default_disk()?;

    let mut sanitizer = svg_sanitizer();

    storage::put("uploads/broken.svg", "<svg><rect></svg>").await?;

    storage::put("uploads/logo.svg", "<svg><rect/></svg>").await?;

    sanitizer.sanitize_svg("uploads/broken.svg", "image/svg+xml").await?;

    sanitizer.sanitize_svg("uploads/logo.svg", "image/svg+xml").await?;

    assert!(sanitizer.svg_sanitize_issues.is_empty());
    Ok(())
}

// ============================================================================
// Leaving Every Other Type Alone
// ============================================================================

#[laravel::test]
async fn should_report_success_and_change_nothing_for_a_file_that_is_not_an_svg(
    _app: Application,
) -> laravel::Result<()> {
    fake_default_disk()?;

    storage::put("uploads/photo.png", "not-really-a-png").await?;

    assert!(svg_sanitizer().sanitize_svg("uploads/photo.png", "image/png").await?);
    assert!(storage::exists("uploads/photo.png").await?);
    assert_eq!(stored_text("uploads/photo.png").await?, "not-really-a-png");
    Ok(())
}
