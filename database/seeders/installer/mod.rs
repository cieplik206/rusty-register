//! Port of Bagisto's installer seeders (`Webkul\Installer\Database\Seeders`), which seed the data
//! a fresh store needs: attributes, customer groups, RMA defaults, the root category, the default
//! inventory source, locales, currencies, countries, the default channel, configuration, CMS
//! pages, theme sections, the administrator role, and the first administrator.

mod attribute;
mod category;
mod cms;
mod core;
mod customer;
mod inventory;
pub mod product;
mod rma;
pub mod shop;
mod social_login;
mod user;

use std::path::PathBuf;

use laravel::db;
use laravel::db::AssertSqlSafe;
use laravel::{storage, str};

use crate::support::translator;

/// The choices `bagisto:install` seeds a store with (the PHP seeders' `$parameters`).
#[derive(Clone, Debug)]
pub struct InstallParameters {
    pub default_locale: String,
    pub allowed_locales: Vec<String>,
    pub default_currency: String,
    pub allowed_currencies: Vec<String>,
    pub admin: AdminAccount,
}

/// The first administrator, created after seeding like `DatabaseManager::createAdminUser()`.
#[derive(Clone, Debug)]
pub struct AdminAccount {
    pub name: String,
    pub email: String,
    pub password: String,
}

impl InstallParameters {
    /// A store using only `locale` and `currency`, as an unattended install seeds it.
    pub fn new(locale: &str, currency: &str) -> Self {
        Self {
            default_locale: locale.to_owned(),
            allowed_locales: vec![locale.to_owned()],
            default_currency: currency.to_owned(),
            allowed_currencies: vec![currency.to_owned()],
            admin: AdminAccount::default(),
        }
    }
}

/// The defaults of `php artisan bagisto:install --no-interaction` with the stock `.env`.
impl Default for InstallParameters {
    fn default() -> Self {
        Self::new("en", "USD")
    }
}

impl Default for AdminAccount {
    fn default() -> Self {
        Self {
            name: "Admin".to_owned(),
            email: "admin@example.com".to_owned(),
            password: "admin123".to_owned(),
        }
    }
}

pub use user::create_admin;

/// Seed a freshly migrated database the way `bagisto:install` does, in the PHP seeders' FK-safe
/// order, then create the first administrator.
pub async fn install(params: &InstallParameters) -> laravel::Result<()> {
    seed_database(params).await?;

    create_admin(&params.admin).await
}

/// `DatabaseSeeder::run($parameters)` with `skip_admin_creation`, as the installer runs it: every
/// seeder, the administrator role included, but not the administrator `createAdminUser()` adds.
pub async fn seed_database(params: &InstallParameters) -> laravel::Result<()> {
    attribute::seed(params).await?;
    customer::seed(params).await?;
    rma::seed().await?;

    category::seed(params).await?;
    inventory::seed(params).await?;
    self::core::seed(params).await?;

    cms::seed(params).await?;
    social_login::seed().await?;
    shop::seed(params).await?;
    user::seed(params).await
}

/// Translate an `installer::app.seeders.*` key for `locale`.
fn trans(key: &str, locale: &str) -> String {
    translator::trans_in(&format!("installer::app.seeders.{key}"), &[], locale)
}

/// Advance the PostgreSQL sequence behind each table's `id` past the explicit ids just inserted,
/// like Bagisto's `SyncsPostgresSequences`.
async fn sync_sequences(tables: &[&str]) -> laravel::Result<()> {
    for &table in tables {
        let Some(sequence) = db::query!("SELECT pg_get_serial_sequence({table}, 'id')")
            .scalar::<Option<String>>()
            .await?
            .flatten()
        else {
            continue;
        };

        let after_rows = db::table(table).max::<i64>("id").await?.unwrap_or(0) + 1;

        // The name comes from pg_get_serial_sequence() for one of our own tables, already quoted...
        let unused = db::table(db::raw!(AssertSqlSafe(sequence.clone())))
            .value::<i64>(db::raw!("CASE WHEN is_called THEN last_value + 1 ELSE last_value END"))
            .await?
            .unwrap_or(1);

        let next = after_rows.max(unused);

        db::query!("SELECT setval({sequence}::regclass, {next}, false)")
            .select()
            .await?;
    }

    Ok(())
}

/// Store a bundled seed image on the public disk under a random name in `directory`, like
/// `Storage::putFile()`, falling back to `default` when `file` isn't bundled.
async fn store_image(directory: &str, file: &str, default: Option<&str>) -> laravel::Result<Option<String>> {
    let Some(source) = [Some(file), default]
        .into_iter()
        .flatten()
        .map(image_path)
        .find(|path| path.is_file())
    else {
        return Ok(None);
    };

    let extension = source
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    let path = format!("{directory}/{}.{extension}", str::random(40));

    let disk = disk("public")?;
    let bytes = tokio::fs::read(&source).await?;
    disk.put(&path, bytes.clone()).await?;

    if path.starts_with("categories/") || path.starts_with("themes/") || path.starts_with("attribute-options/") {
        crate::image_cache::controller::prepare_bytes(&path, &bytes, &disk).await?;
    }
    Ok(Some(path))
}

/// Set while the default seeder fills a fresh database, so it writes to the public disk without
/// resolving it: `seed_once` runs it inside the first test application of each copy of the test
/// database, which must still be able to fake its disks afterwards.
pub(crate) const BUILDING_DISKS: &str = "seeders.building_disks";

/// A disk resolved by name, so a faked disk receives the files, unless the default seeder is
/// filling a fresh database.
fn disk(name: &str) -> laravel::Result<storage::Disk> {
    if laravel::context::get_hidden::<bool>(BUILDING_DISKS).unwrap_or(false) {
        let config = laravel::config()
            .filesystems
            .disks
            .get(name)
            .cloned()
            .ok_or_else(|| laravel::Error::msg(format!("the {name} disk isn't configured")))?;

        return storage::build(config);
    }

    storage::disk(name)
}

fn image_path(file: &str) -> PathBuf {
    data_path("images").join(file)
}

/// The installer's bundled sample data, read from the package's own directory: unlike views and
/// assets, an application doesn't publish it.
pub(crate) fn data_path(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("database/seeders/installer/data")
        .join(path)
}
