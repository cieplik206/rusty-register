//! Port of `Installer/tests/Feature/InstallerForceTest.php`.
//!
//! PHP inspects the command class: its input definition, the `ConfirmableTrait` it uses and the
//! `int` return type of `handle()`. The Rust command is a function, so those three become the
//! behaviour they stand for: `bagisto:install --help` lists `--force`, an install into production
//! asks Laravel's confirmation (`confirmToProceed`'s "Are you sure you want to run this command?"),
//! and refusing it ends the command with a failing exit code. The last case reads the command's
//! source, as PHP does, for every confirmable command it runs being given `--force`: Rust has no
//! `$this->call($command, ['--force' => true])`, so the command line it runs is written as the
//! arguments `"{command}", "--force"`.

use laravel::testing::prelude::*;

/// The installer's own source.
fn installer_source() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/console/installer.rs");

    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// An application running in production, where installing needs a confirmation. The test
/// database is only refreshed in the `testing` environment, and an install that did not ask would
/// drop every table, so this application points at a database that cannot be reached.
fn production_app() -> Application {
    Application::configure()
        .with_providers(|providers| {
            providers.add(app::RustyRegisterServiceProvider);
        })
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://postgres@127.0.0.1:9/unreachable"),
            ("CACHE_STORE", "memory"),
            ("SESSION_DRIVER", "memory"),
            ("QUEUE_CONNECTION", "sync"),
        ])
        .create()
}

// ============================================================================
// Installing Into Production
// ============================================================================

#[laravel::test]
async fn should_take_a_force_option_so_an_unattended_install_into_production_is_possible(app: Application) {
    app.command("bagisto:install --help")
        .await
        .assert_successful()
        .assert_output_contains("--force");
}

#[laravel::test(app = production_app)]
async fn should_ask_before_installing_which_is_what_the_force_option_answers(app: Application) {
    app.command("bagisto:install")
        .expects_confirmation("Are you sure you want to run this command?", false)
        .await
        .assert_asked("Are you sure you want to run this command?");
}

#[laravel::test(app = production_app)]
async fn should_report_a_refused_install_to_the_shell_rather_than_exiting_as_though_it_had_run(app: Application) {
    app.command("bagisto:install")
        .expects_confirmation("Are you sure you want to run this command?", false)
        .await
        .assert_failed();
}

// ============================================================================
// Carrying The Confirmation Down
// ============================================================================

fn forces_the_confirmable_command(command: &str) {
    let handle = installer_source();

    let call = format!("\"{command}\", \"--force\"");

    assert!(
        handle.contains(&call),
        "the installer does not run `{command}` with --force"
    );
}

#[laravel::test]
async fn should_force_every_confirmable_command_it_calls_so_none_of_them_asks_a_second_time__key_generate(
    _app: Application,
) {
    forces_the_confirmable_command("key:generate");
}

#[laravel::test]
async fn should_force_every_confirmable_command_it_calls_so_none_of_them_asks_a_second_time__db_wipe(
    _app: Application,
) {
    forces_the_confirmable_command("db:wipe");
}

#[laravel::test]
async fn should_force_every_confirmable_command_it_calls_so_none_of_them_asks_a_second_time__migrate_fresh(
    _app: Application,
) {
    forces_the_confirmable_command("migrate:fresh");
}
