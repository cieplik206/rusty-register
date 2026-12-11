//! Port of `packages/Webkul/ImageCache/src/Templates`: the package's own templates, serving a core
//! size the configuration leaves out or maps to something the image cache cannot apply.

use super::{Filter, Image, Template};

/// Port of `Webkul\ImageCache\Templates\Small`: thumbnails at 100x100 pixels.
#[derive(Debug, Clone)]
pub struct Small {
    pub width: u32,
    pub height: u32,
}

/// Port of `Webkul\ImageCache\Templates\Medium`: images at 300x300 pixels.
#[derive(Debug, Clone)]
pub struct Medium {
    pub width: u32,
    pub height: u32,
}

/// Port of `Webkul\ImageCache\Templates\Large`: images at 600x600 pixels.
#[derive(Debug, Clone)]
pub struct Large {
    pub width: u32,
    pub height: u32,
}

impl Default for Small {
    fn default() -> Self {
        Self {
            width: 100,
            height: 100,
        }
    }
}

impl Default for Medium {
    fn default() -> Self {
        Self {
            width: 300,
            height: 300,
        }
    }
}

impl Default for Large {
    fn default() -> Self {
        Self {
            width: 600,
            height: 600,
        }
    }
}

macro_rules! cover_template {
    ($template:ident, $class:literal) => {
        impl $template {
            /// `getWidth()`.
            pub fn width(&self) -> u32 {
                self.width
            }

            /// `getHeight()`.
            pub fn height(&self) -> u32 {
                self.height
            }
        }

        impl Filter for $template {
            /// `applyFilter($image)`: the image covering the template's size.
            fn apply_filter(&self, image: Image) -> laravel::Result<Image> {
                Ok(image.cover(self.width, self.height))
            }
        }

        impl Template for $template {
            const CLASS: &'static str = $class;

            fn make() -> laravel::Result<Self> {
                Ok(Self::default())
            }
        }
    };
}

cover_template!(Small, "Webkul\\ImageCache\\Templates\\Small");
cover_template!(Medium, "Webkul\\ImageCache\\Templates\\Medium");
cover_template!(Large, "Webkul\\ImageCache\\Templates\\Large");
