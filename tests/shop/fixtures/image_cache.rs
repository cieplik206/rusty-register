//! Port of `packages/Webkul/Shop/tests/Fixtures/ImageCache`: image templates, template registries
//! and disk adapters the image cache tests configure.
//!
//! PHP makes each class exist through the autoloader; here each template is registered under its
//! PHP class name by [`register`], which every test calls first, as a `beforeEach` would.
//! `NotATemplate` and `HiddenFilter` are classes that exist but offer the image cache no public
//! filter, so they are never registered as templates.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use app::image_cache::{
    self, BindingResolution, BoxFuture, CheckedSets, FilesystemOperationFailed, Filter, Image, ImageDisk, Small,
    Template, TemplateRegistry, TemplateValue, is_valid_template,
};

/// Makes every fixture template exist under its PHP class name.
pub fn register() {
    image_cache::register_template::<AbortingFilter>();
    image_cache::register_template::<CategoryCard>();
    image_cache::register_template::<FailingFilter>();
    image_cache::register_template::<InjectedFilter>();
    image_cache::register_template::<PosterSmall>();
    image_cache::register_template::<ProductCard>();
    image_cache::register_template::<RespondingFilter>();
    image_cache::register_template::<SizedFilter>();
    image_cache::register_template::<SquareProductCard>();
    image_cache::register_template::<WideSmall>();
}

/// PHP's `\Error`: a failure carrying a message, or none.
#[derive(Debug, Clone, Default)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// `AbortingFilter`: aborts with a status the way a theme's own filter might, before the image is
/// processed.
pub struct AbortingFilter;

impl Filter for AbortingFilter {
    fn apply_filter(&self, _image: Image) -> laravel::Result<Image> {
        Err(laravel::abort(403))
    }
}

impl Template for AbortingFilter {
    const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\AbortingFilter";

    fn make() -> laravel::Result<Self> {
        Ok(Self)
    }
}

/// `CategoryCard`: crops the image to a square category card.
pub struct CategoryCard;

impl Filter for CategoryCard {
    fn apply_filter(&self, image: Image) -> laravel::Result<Image> {
        Ok(image.cover(180, 180))
    }
}

impl Template for CategoryCard {
    const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\CategoryCard";

    fn make() -> laravel::Result<Self> {
        Ok(Self)
    }
}

/// `CountingTemplateRegistry`: counts each template entry checked, then checks it as the registry
/// does.
#[derive(Default)]
pub struct CountingTemplateRegistry {
    checked: CheckedSets,
    /// How many template entries this registry has checked.
    pub checks: AtomicUsize,
}

impl TemplateRegistry for CountingTemplateRegistry {
    fn checked(&self) -> &CheckedSets {
        &self.checked
    }

    fn is_valid(&self, theme_code: Option<&str>, name: &str, template: &TemplateValue) -> bool {
        self.checks.fetch_add(1, Ordering::SeqCst);

        is_valid_template(theme_code, name, template)
    }
}

/// `FailingFilter`: fails the way a theme's own filter might, before the image is processed.
pub struct FailingFilter;

impl Filter for FailingFilter {
    fn apply_filter(&self, _image: Image) -> laravel::Result<Image> {
        Err(Error("The filter could not run.".to_owned()).into())
    }
}

impl Template for FailingFilter {
    const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\FailingFilter";

    fn make() -> laravel::Result<Self> {
        Ok(Self)
    }
}

/// `HiddenFilter`: resizes the image, out of the image cache's reach.
pub struct HiddenFilter;

impl HiddenFilter {
    pub const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\HiddenFilter";

    #[expect(dead_code, reason = "the filter is protected in PHP, so nothing may call it")]
    fn apply_filter(&self, image: Image) -> Image {
        image.cover(10, 10)
    }
}

/// `InjectedFilter`: built with the template the container injects for it to crop through.
pub struct InjectedFilter {
    card: SquareProductCard,
}

impl Filter for InjectedFilter {
    fn apply_filter(&self, image: Image) -> laravel::Result<Image> {
        self.card.apply_filter(image)
    }
}

impl Template for InjectedFilter {
    const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\InjectedFilter";

    fn make() -> laravel::Result<Self> {
        Ok(Self {
            card: SquareProductCard::make()?,
        })
    }
}

/// `NotATemplate`: a class that applies nothing to an image.
pub struct NotATemplate;

impl NotATemplate {
    pub const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\NotATemplate";

    /// Describes the class, which applies nothing to an image.
    #[expect(
        dead_code,
        reason = "the image cache never calls it, which is what the fixture is for"
    )]
    pub fn describe(&self) -> &'static str {
        "Not an image template."
    }
}

/// `PosterSmall extends Small`: small images at 300x200 pixels.
pub struct PosterSmall(Small);

impl Default for PosterSmall {
    fn default() -> Self {
        Self(Small {
            width: 300,
            height: 200,
        })
    }
}

impl Filter for PosterSmall {
    fn apply_filter(&self, image: Image) -> laravel::Result<Image> {
        self.0.apply_filter(image)
    }
}

impl Template for PosterSmall {
    const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\PosterSmall";

    fn make() -> laravel::Result<Self> {
        Ok(Self::default())
    }
}

/// `ProductCard`: crops the image to a portrait product card.
pub struct ProductCard;

impl Filter for ProductCard {
    fn apply_filter(&self, image: Image) -> laravel::Result<Image> {
        Ok(image.cover(240, 320))
    }
}

impl Template for ProductCard {
    const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\ProductCard";

    fn make() -> laravel::Result<Self> {
        Ok(Self)
    }
}

/// `RespondingFilter`: aborts with a response of its own the way a theme's own filter might,
/// before the image is processed. PHP aborts with `response()->noContent()`; the abort here carries
/// that response's status.
pub struct RespondingFilter;

impl Filter for RespondingFilter {
    fn apply_filter(&self, _image: Image) -> laravel::Result<Image> {
        Err(laravel::abort(204))
    }
}

impl Template for RespondingFilter {
    const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\RespondingFilter";

    fn make() -> laravel::Result<Self> {
        Ok(Self)
    }
}

/// `SizedFilter`: built with the size it crops to, which the container has no way to supply.
pub struct SizedFilter {
    size: u32,
}

impl Filter for SizedFilter {
    fn apply_filter(&self, image: Image) -> laravel::Result<Image> {
        Ok(image.cover(self.size, self.size))
    }
}

impl Template for SizedFilter {
    const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\SizedFilter";

    /// The container's failure to build the class, as Laravel words it for the `int $size`
    /// constructor parameter.
    fn make() -> laravel::Result<Self> {
        Err(BindingResolution(format!(
            "Unresolvable dependency resolving [Parameter #0 [ <required> int $size ]] in class {}",
            Self::CLASS
        ))
        .into())
    }
}

/// `SquareProductCard`: crops the image to a square product card.
pub struct SquareProductCard;

impl Filter for SquareProductCard {
    fn apply_filter(&self, image: Image) -> laravel::Result<Image> {
        Ok(image.cover(200, 200))
    }
}

impl Template for SquareProductCard {
    const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\SquareProductCard";

    fn make() -> laravel::Result<Self> {
        Ok(Self)
    }
}

/// `UnreadableFilesAdapter extends LocalFilesystemAdapter`: a local disk rooted at a directory
/// that refuses every read, as a bucket does for an object it holds but will not hand over.
pub struct UnreadableFilesAdapter {
    root: PathBuf,
}

impl UnreadableFilesAdapter {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `write($path, $contents)`, which the adapter keeps from the local adapter.
    pub async fn put(&self, path: &str, contents: &[u8]) -> std::io::Result<()> {
        let location = self.root.join(path);
        if let Some(directory) = location.parent() {
            tokio::fs::create_dir_all(directory).await?;
        }

        tokio::fs::write(location, contents).await
    }

    fn root(&self) -> &Path {
        &self.root
    }
}

impl ImageDisk for UnreadableFilesAdapter {
    fn read<'a>(&'a self, path: &'a str) -> BoxFuture<'a, Result<Vec<u8>, FilesystemOperationFailed>> {
        Box::pin(async move {
            Err(FilesystemOperationFailed::UnableToReadFile {
                location: path.to_owned(),
                reason: "Access Denied.".to_owned(),
            })
        })
    }

    fn file_exists<'a>(&'a self, path: &'a str) -> BoxFuture<'a, Result<bool, FilesystemOperationFailed>> {
        Box::pin(async move {
            tokio::fs::try_exists(self.root().join(path)).await.map_err(|error| {
                FilesystemOperationFailed::UnableToCheckFileExistence {
                    location: path.to_owned(),
                    reason: error.to_string(),
                }
            })
        })
    }
}

/// `UnreachableBucketAdapter extends UnreadableFilesAdapter`: also fails to say whether a file is
/// held, as a bucket does whose endpoint cannot be reached.
pub struct UnreachableBucketAdapter(UnreadableFilesAdapter);

impl UnreachableBucketAdapter {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self(UnreadableFilesAdapter::new(root))
    }
}

impl ImageDisk for UnreachableBucketAdapter {
    fn read<'a>(&'a self, path: &'a str) -> BoxFuture<'a, Result<Vec<u8>, FilesystemOperationFailed>> {
        self.0.read(path)
    }

    fn file_exists<'a>(&'a self, path: &'a str) -> BoxFuture<'a, Result<bool, FilesystemOperationFailed>> {
        Box::pin(async move {
            Err(FilesystemOperationFailed::UnableToCheckFileExistence {
                location: path.to_owned(),
                reason: "Could not resolve host.".to_owned(),
            })
        })
    }
}

/// `WideSmall extends Small`: small images at 400x100 pixels.
pub struct WideSmall(Small);

impl Default for WideSmall {
    fn default() -> Self {
        Self(Small {
            width: 400,
            height: 100,
        })
    }
}

impl Filter for WideSmall {
    fn apply_filter(&self, image: Image) -> laravel::Result<Image> {
        self.0.apply_filter(image)
    }
}

impl Template for WideSmall {
    const CLASS: &'static str = "Webkul\\Shop\\Tests\\Fixtures\\ImageCache\\WideSmall";

    fn make() -> laravel::Result<Self> {
        Ok(Self::default())
    }
}
