//! Bagisto's `Webkul\Theme` package: the storefront themes, the section types each offers, and the
//! sections the Appearance editor places on a channel's home page.

pub mod section_schema;
pub mod section_types;
pub mod sections;
pub mod slide_schedule;
pub mod theme_catalog;

/// Port of `Webkul\Theme\Enums\SectionTypeEnum`: the core section types, in the order the editor
/// offers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SectionTypeEnum {
    ImageCarousel,
    ProductCarousel,
    CategoryCarousel,
    FooterLinks,
    StaticContent,
    ServicesContent,
}

impl SectionTypeEnum {
    /// `SectionTypeEnum::cases()`.
    pub const CASES: [Self; 6] = [
        Self::ImageCarousel,
        Self::ProductCarousel,
        Self::CategoryCarousel,
        Self::FooterLinks,
        Self::StaticContent,
        Self::ServicesContent,
    ];

    /// `$case->value`: the code a section of this type is stored under.
    pub const fn value(self) -> &'static str {
        match self {
            Self::ImageCarousel => "image_carousel",
            Self::ProductCarousel => "product_carousel",
            Self::CategoryCarousel => "category_carousel",
            Self::FooterLinks => "footer_links",
            Self::StaticContent => "static_content",
            Self::ServicesContent => "services_content",
        }
    }

    /// `SectionTypeEnum::getValues()`.
    pub fn values() -> Vec<&'static str> {
        Self::CASES.into_iter().map(Self::value).collect()
    }

    /// `$case->getClassName()`: the PHP class that implements the type, which a theme may name in
    /// its `customize.sections` to offer it.
    pub const fn class_name(self) -> &'static str {
        match self {
            Self::ImageCarousel => "Webkul\\Theme\\Sections\\ImageCarousel",
            Self::ProductCarousel => "Webkul\\Theme\\Sections\\ProductCarousel",
            Self::CategoryCarousel => "Webkul\\Theme\\Sections\\CategoryCarousel",
            Self::FooterLinks => "Webkul\\Theme\\Sections\\FooterLinks",
            Self::StaticContent => "Webkul\\Theme\\Sections\\StaticContent",
            Self::ServicesContent => "Webkul\\Theme\\Sections\\ServicesContent",
        }
    }

    /// `SectionTypeEnum::getClassNames()`.
    pub fn class_names() -> Vec<&'static str> {
        Self::CASES.into_iter().map(Self::class_name).collect()
    }

    /// `SectionTypeEnum::tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::CASES.into_iter().find(|case| case.value() == value)
    }
}

/// Port of `Webkul\Theme\Exceptions\InvalidSectionType`: a theme declared an entry in
/// `customize.sections` that is neither a core section type nor a section type class.
#[derive(Debug, thiserror::Error)]
#[error("Section type [{0}] must be a core section type or a class extending Webkul\\Theme\\Sections\\SectionType.")]
pub struct InvalidSectionType(pub String);
