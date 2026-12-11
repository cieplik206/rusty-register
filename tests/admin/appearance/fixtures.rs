//! Port of `packages/Webkul/Admin/tests/Fixtures/Sections`: the section types the Appearance tests
//! give their own themes, each built from the core type its PHP class extends.

use app::theme::SectionTypeEnum;
use app::theme::section_types::{self, Kind, SectionType};
use serde_json::json;

pub const DEALS_CAROUSEL: &str = "Webkul\\Admin\\Tests\\Fixtures\\Sections\\DealsCarousel";
pub const HERO_SECTION: &str = "Webkul\\Admin\\Tests\\Fixtures\\Sections\\HeroSection";
pub const LOOKBOOK_SECTION: &str = "Webkul\\Admin\\Tests\\Fixtures\\Sections\\LookbookSection";
pub const NARROW_FOOTER_LINKS: &str = "Webkul\\Admin\\Tests\\Fixtures\\Sections\\NarrowFooterLinks";
pub const PREMIUM_PRODUCT_CAROUSEL: &str = "Webkul\\Admin\\Tests\\Fixtures\\Sections\\PremiumProductCarousel";
pub const PRODUCT_CAROUSEL_OVERRIDE: &str = "Webkul\\Admin\\Tests\\Fixtures\\Sections\\ProductCarouselOverride";

/// Makes the fixture classes known, as PHP's autoloader finds them.
pub fn register() {
    section_types::register(DEALS_CAROUSEL, deals_carousel);
    section_types::register(HERO_SECTION, hero_section);
    section_types::register(LOOKBOOK_SECTION, lookbook_section);
    section_types::register(NARROW_FOOTER_LINKS, narrow_footer_links);
    section_types::register(PREMIUM_PRODUCT_CAROUSEL, premium_product_carousel);
    section_types::register(PRODUCT_CAROUSEL_OVERRIDE, product_carousel_override);
}

/// `DealsCarousel extends ProductCarousel`: its own code, title and icon, and an `on_sale` filter
/// after the core ones.
pub fn deals_carousel() -> SectionType {
    SectionType {
        class: DEALS_CAROUSEL.to_owned(),
        code: "deals_carousel".to_owned(),
        title: Some("admin::app.appearance.sections.edit.featured".to_owned()),
        icon: "icon-sales".to_owned(),
        kind: Kind::ProductCarousel {
            extra_filter_keys: vec![json!({ "value": "on_sale", "label": "On Sale", "options": [] })],
        },
        ..SectionType::core(SectionTypeEnum::ProductCarousel)
    }
}

/// `HeroSection extends SectionType`.
pub fn hero_section() -> SectionType {
    SectionType::plain(HERO_SECTION, "hero")
}

/// `LookbookSection extends SectionType`, of which a channel holds one.
pub fn lookbook_section() -> SectionType {
    SectionType {
        singleton: true,
        ..SectionType::plain(LOOKBOOK_SECTION, "lookbook")
    }
}

/// `NarrowFooterLinks extends FooterLinks`, laying out three columns at most.
pub fn narrow_footer_links() -> SectionType {
    SectionType {
        class: NARROW_FOOTER_LINKS.to_owned(),
        kind: Kind::FooterLinks { max_columns: Some(3) },
        ..SectionType::core(SectionTypeEnum::FooterLinks)
    }
}

/// `PremiumProductCarousel extends ProductCarousel`, under a code of its own.
pub fn premium_product_carousel() -> SectionType {
    SectionType {
        class: PREMIUM_PRODUCT_CAROUSEL.to_owned(),
        code: "premium_product_carousel".to_owned(),
        ..SectionType::core(SectionTypeEnum::ProductCarousel)
    }
}

/// `ProductCarouselOverride extends ProductCarousel`, replacing the core type under its code.
pub fn product_carousel_override() -> SectionType {
    SectionType {
        class: PRODUCT_CAROUSEL_OVERRIDE.to_owned(),
        ..SectionType::core(SectionTypeEnum::ProductCarousel)
    }
}
