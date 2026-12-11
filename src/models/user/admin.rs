use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::notification::ReceivesMail;
use laravel::time::Timestamp;

use super::Role;

#[model]
pub struct Admin {
    pub id: u32,
    pub name: String,
    pub email: String,
    #[serde(skip)]
    pub password: Option<PasswordHash>,
    #[serde(skip)]
    pub api_token: Option<String>,
    #[default]
    pub status: bool,
    pub role_id: u32,
    pub image: Option<String>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[serde(skip)]
    pub two_factor_secret: Option<String>,
    #[default]
    pub two_factor_enabled: bool,
    #[serde(skip)]
    pub two_factor_backup_codes: Option<serde_json::Value>,
    pub two_factor_verified_at: Option<Timestamp>,
    pub two_factor_last_used_window: Option<u64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub role: BelongsTo<Role>,
}

impl Authenticatable for Admin {
    type Id = u32;

    fn auth_id(&self) -> u32 {
        self.id
    }

    fn auth_password(&self) -> Option<&PasswordHash> {
        self.password.as_ref()
    }

    fn remember_token(&self) -> Option<&str> {
        self.remember_token.as_ref().map(RememberToken::as_str)
    }
}

/// Bagisto notifies an admin by email, at their own address (Laravel's `Notifiable`).
impl ReceivesMail for Admin {
    fn mail_address(&self) -> Option<Address> {
        Some(Address::new(&self.email).with_name(&self.name))
    }
}

#[factory(Admin)]
pub struct AdminFactory;

impl AdminFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Admin> {
        let name: String = fake
            .name()
            .chars()
            .filter(|c| c.is_ascii_alphabetic() || *c == ' ')
            .collect();

        create!(Admin {
            name,
            email: fake.unique().email(),
            password: Some(PasswordHash::from(
                "$2y$10$92IXUNpkjO0rOQ5byMi.Ye4oKoEa3Ro9llC/.og/at2.uheWG/igi"
            )),
            role_id: 1u32,
            status: true,
        })
    }
}
