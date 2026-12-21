use laravel::config::Section;

/// Bagisto's own settings from `config/app.php`.
#[derive(Debug, Clone, Section)]
pub struct Bagisto {
    #[env("BLOG_PATH", default = "blog")]
    pub blog_path: String,
    #[env("BLOG_REGISTER_PUBLIC_ROUTES", default = true)]
    pub blog_register_public_routes: bool,
    #[env("BLOG_ARTICLE_PATH")]
    pub blog_article_path: Option<String>,
    #[env("BLOG_CATEGORY_PATH")]
    pub blog_category_path: Option<String>,
    #[env("BLOG_TIMEZONE")]
    pub blog_timezone: Option<String>,

    /// The admin panel's URL prefix.
    #[env("APP_ADMIN_URL", default = "admin")]
    pub admin_url: String,

    /// The code of the default channel.
    #[env("APP_CHANNEL", default = "default")]
    pub channel: String,

    /// The code of the base currency.
    #[env("APP_CURRENCY", default = "USD")]
    pub currency: String,

    /// Whether a refund alone puts shipped physical units back into sellable stock.
    /// Unshipped reservations are always released. Storefront visibility is a separate policy.
    #[env("RR_RESTOCK_REFUNDED_SHIPMENTS", default = true)]
    pub restock_refunded_shipments: bool,

    #[env("APP_TIMEZONE", default = "Asia/Kolkata")]
    pub timezone: String,

    #[env("APP_DEFAULT_COUNTRY")]
    pub default_country: Option<String>,
}
