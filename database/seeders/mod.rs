pub mod installer;

use laravel::db::seeder;

pub use installer::{AdminAccount, InstallParameters, install};

/// Seed the data a fresh store needs, like `php artisan bagisto:install --no-interaction`.
///
/// It isn't the default seeder: the application keeps its own `database` seeder, and
/// `laravel db:seed bagisto` runs this one.
#[seeder(without_events)]
pub async fn bagisto() -> laravel::Result<()> {
    laravel::context::add_hidden(installer::BUILDING_DISKS, true);

    let installed = install(&InstallParameters::default()).await;

    laravel::context::forget_hidden(installer::BUILDING_DISKS);

    installed
}
