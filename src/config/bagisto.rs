use laravel::config::Section;

/// Bagisto's own settings from `config/app.php`.
#[derive(Debug, Clone, Section)]
pub struct Bagisto {
    /// The admin panel's URL prefix.
    #[env("APP_ADMIN_URL", default = "admin")]
    pub admin_url: String,

    /// The code of the default channel.
    #[env("APP_CHANNEL", default = "default")]
    pub channel: String,

    /// The code of the base currency.
    #[env("APP_CURRENCY", default = "USD")]
    pub currency: String,

    #[env("APP_TIMEZONE", default = "Asia/Kolkata")]
    pub timezone: String,

    #[env("APP_DEFAULT_COUNTRY")]
    pub default_country: Option<String>,
}
