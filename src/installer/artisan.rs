//! `$this->call($command, $options)` and `Artisan::call($command, $options)` for the installer.
//!
//! Laravel for Rust has no API for running one command from another, so the installer runs the
//! command line in a new process of the application's own binary: the same command, in the same
//! application, with the same arguments. The child reads the `.env` the installer just wrote; the
//! keys `loadEnvConfigs()` puts into Bagisto's configuration before it calls the command are passed
//! from that file, so a value the parent process was started with does not hide them.

use laravel::console::Console;
use laravel::process::{Process, ProcessResult};

use super::environment_manager::{LOADED_KEYS, get_env_variable};

/// Run `arguments` (a command and its options) in a new process of this application.
pub async fn run(arguments: &[&str]) -> laravel::Result<ProcessResult> {
    let binary = std::env::current_exe()?;

    let mut command_line = vec![binary.to_string_lossy().into_owned()];
    command_line.extend(arguments.iter().map(|argument| (*argument).to_owned()));

    let mut process = Process::new(command_line).forever();

    for key in LOADED_KEYS {
        if let Some(value) = get_env_variable(key, None) {
            process = process.env(key, value);
        }
    }

    process.run().await
}

/// `$this->call(..)`: run the command and show what it printed. A command that failed fails the
/// caller, as the exception it would have thrown in the same process does.
pub async fn call(console: &mut Console, arguments: &[&str]) -> laravel::Result<()> {
    let result = run(arguments).await?;

    for line in result.output().lines().chain(result.error_output().lines()) {
        console.line(line);
    }

    if result.successful() {
        return Ok(());
    }

    Err(laravel::Error::msg(format!(
        "The `{}` command failed with exit status {}.",
        arguments.join(" "),
        result.exit_code().unwrap_or(1)
    )))
}
