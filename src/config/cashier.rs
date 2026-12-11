use laravel::config::Section;

/// Laravel Cashier's `config/cashier.php`, which Bagisto leaves unpublished: the Stripe secret key
/// its payment page (`cashier.payment`) talks to Stripe with.
#[derive(Debug, Clone, Section)]
pub struct Cashier {
    #[env("STRIPE_SECRET")]
    pub secret: Option<String>,
}
