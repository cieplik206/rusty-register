//! Port of `packages/Webkul/Shop/src/CacheFilters`: the storefront's image cache templates, which
//! `config/imagecache.php` maps the core sizes to. Each cuts an image at the size the subject it is
//! served for is shown at, read from the requested url.

use crate::image_cache::{Filter, Image, Template};

tokio::task_local! { pub(crate) static SOURCE: String; }

/// `url()->current()`: the url of the current request, without its query string.
fn current_url() -> String {
    crate::support::core::try_current()
        .map(|core| core.request().url.clone())
        .unwrap_or_default()
}

/// The size an image is cut at for the subject the url serves: products, categories, attribute
/// options, or else a banner.
fn size_for(sizes: [(u32, u32); 4]) -> (u32, u32) {
    let url = SOURCE.try_with(Clone::clone).unwrap_or_else(|_| current_url());

    if url.contains("/products") {
        sizes[0]
    } else if url.contains("/categories") {
        sizes[1]
    } else if url.contains("/attribute-options") {
        sizes[2]
    } else {
        sizes[3]
    }
}

macro_rules! cache_filter {
    ($(#[$doc:meta])* $filter:ident, $class:literal, $sizes:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $filter;

        impl Filter for $filter {
            /// `applyFilter($image)`: the image covering the size its subject is shown at.
            fn apply_filter(&self, image: Image) -> laravel::Result<Image> {
                let (width, height) = size_for($sizes);

                Ok(image.cover(width, height))
            }
        }

        impl Template for $filter {
            const CLASS: &'static str = $class;

            fn make() -> laravel::Result<Self> {
                Ok(Self)
            }
        }
    };
}

cache_filter!(
    /// Port of `Webkul\Shop\CacheFilters\Small`.
    Small,
    "Webkul\\Shop\\CacheFilters\\Small",
    [(100, 100), (80, 80), (60, 60), (768, 280)]
);

cache_filter!(
    /// Port of `Webkul\Shop\CacheFilters\Medium`.
    Medium,
    "Webkul\\Shop\\CacheFilters\\Medium",
    [(350, 360), (110, 110), (210, 210), (1024, 372)]
);

cache_filter!(
    /// Port of `Webkul\Shop\CacheFilters\Large`.
    Large,
    "Webkul\\Shop\\CacheFilters\\Large",
    [(560, 610), (165, 165), (330, 330), (1280, 467)]
);
