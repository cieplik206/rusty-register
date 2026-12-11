//! Port of `Illuminate\Console\ConfirmableTrait`, which Laravel for Rust's own commands keep to
//! themselves.

use laravel::console::Console;

/// `confirmToProceed($warning)`: in production, unless `force`, show the warning and ask Laravel's
/// confirmation, which an unattended run answers with its default, no.
pub async fn confirm_to_proceed(console: &mut Console, warning: &str, force: bool) -> laravel::Result<bool> {
    if !laravel::config().app.env.is_production() || force {
        return Ok(true);
    }

    console.warn(warning);

    let confirmed = console
        .confirm("Are you sure you want to run this command?")
        .default(false)
        .await?;

    if !confirmed {
        console.warn("Command cancelled.");

        return Ok(false);
    }

    Ok(true)
}
