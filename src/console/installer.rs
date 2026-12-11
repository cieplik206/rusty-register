//! Port of `Webkul\Installer\Console\Commands\Installer` (`bagisto:install`).
//!
//! Bagisto calls `key:generate`, `db:wipe`, `migrate:fresh`, `indexer:index` and `optimize:clear`
//! in the same process; here they run in a new process of the application (`installer::artisan`).
//! `storage:link` has no counterpart: the application serves the public disk at `/storage` itself,
//! so there is no link to create. `optimize:clear` is `cache:clear`, the only cache the
//! application keeps between runs.

use laravel::console::{Choice, Console, command};
use laravel::process::Process;

use super::confirmable::confirm_to_proceed;
use crate::http::middleware::installer::BagistoInstalled;
use crate::installer::environment_manager::{self, database_url, env_path, get_env_variable, update_env_variable};
use crate::installer::{artisan, database_manager};
use crate::seeders::InstallParameters;
use crate::support::core::{supported_currencies, supported_locales};

/// `$fillableEnvVariables`: the details the installer writes into the `.env`.
const FILLABLE_ENV_VARIABLES: [&str; 12] = [
    "APP_NAME",
    "APP_URL",
    "APP_TIMEZONE",
    "APP_LOCALE",
    "APP_CURRENCY",
    "DB_CONNECTION",
    "DB_HOST",
    "DB_PORT",
    "DB_DATABASE",
    "DB_PREFIX",
    "DB_USERNAME",
    "DB_PASSWORD",
];

/// `SupportedDatabaseEnum::options()`, of which the port runs on PostgreSQL alone.
const DATABASE_CONNECTIONS: [&str; 1] = ["pgsql"];

/// `Templates/on-boarding.php`, which `ComposerEvents::postCreateProject()` prints.
const ON_BOARDING_ART: &str = r" ____              _     _
| __ )  __ _  __ _(_)___| |_ ___
|  _ \ / _` |/ _` | / __| __/ _ \
| |_) | (_| | (_| | \__ \ || (_) |
|____/ \__,_|\__, |_|___/\__\___/
             |___/
";

const ON_BOARDING_WELCOME: [&str; 2] = [
    "Welcome to the <fg=green>Bagisto</> project! Bagisto Community is an <fg=yellow>open-source e-commerce ecosystem </>",
    "which is built on top of Laravel and Vue.js.",
];

const ON_BOARDING_FOOTER: &str = "Made with 💖  by the Bagisto Team. Happy helping :)";

/// Bagisto installer. Use the global --no-interaction (-n) option for an unattended install that
/// uses the existing `.env`, creates the default admin user and skips sample products. Add
/// --demo-samples to also seed demo/sample product data, and --force to install into a production
/// environment, which drops every existing table.
#[command("bagisto:install")]
async fn installer(
    /// Seed demo/sample product data (useful with --no-interaction).
    #[arg(long)]
    demo_samples: bool,
    /// Install without asking for confirmation, which an install into a production environment is
    /// otherwise refused without.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    if !confirm_to_proceed(console, "Installing drops every table in the database.", force).await? {
        return Ok(1);
    }

    let no_interaction = !console.is_interactive();

    let mut env_details = EnvDetails::default();

    if !env_path().exists() {
        console.info("Creating the environment configuration file.");

        let base_path = &laravel::config().app.base_path;

        tokio::fs::copy(base_path.join(".env.example"), env_path()).await?;
    } else {
        console.info("Great! your environment configuration file already exists.");
    }

    if no_interaction {
        console.warn(
            "Skipping environment check. This will assume that the `.env` file is already configured. If not, please create it manually.",
        );
    } else {
        ask_details_and_update_env(console, &mut env_details).await?;
    }

    update_env_variables(&env_details)?;

    load_env_configs(console).await?;

    console.warn("Step: Generating key...");
    artisan::call(console, &["key:generate", "--force"]).await?;

    console.warn("Step: Migrating all tables...");

    wipe_and_migrate(console).await?;

    console.warn("Step: Seeding basic data for Bagisto kickstart...");
    database_manager::seed(&seeder_configuration(&env_details)).await;
    console.info("Basic data seeded successfully.");

    // `$this->call('storage:link')`: the public disk is served without a link.
    console.warn("Step: Linking storage directory...");

    if !no_interaction {
        console.warn("Step: Create admin credentials...");

        ask_for_admin_details(console, &env_details, demo_samples).await?;
    } else if database_manager::create_admin_user(None, None, None).await {
        if demo_samples {
            install_sample_products(console, &env_details).await?;
        }

        finalize_installation(
            console,
            database_manager::DEFAULT_ADMIN_EMAIL,
            database_manager::DEFAULT_ADMIN_PASSWORD,
        )
        .await?;
    }

    console.warn("Step: Clearing cached bootstrap files...");
    artisan::call(console, &["cache:clear"]).await?;

    if !no_interaction {
        ask_to_explore_cloud_hosting(console).await?;
    }

    post_create_project(console);

    Ok(0)
}

/// `$envDetails`: the answers given so far, by `.env` key, and the allowed locales and currencies.
#[derive(Default)]
struct EnvDetails {
    values: Vec<(&'static str, String)>,
    allowed_locales: Option<Vec<String>>,
    allowed_currencies: Option<Vec<String>>,
}

impl EnvDetails {
    fn get(&self, key: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value.as_str())
    }

    fn set(&mut self, key: &'static str, value: String) {
        self.values.retain(|(name, _)| *name != key);
        self.values.push((key, value));
    }
}

/// `askDetailsAndUpdateEnv()`.
async fn ask_details_and_update_env(console: &mut Console, env_details: &mut EnvDetails) -> laravel::Result<()> {
    ask_for_application_details(console, env_details).await?;

    ask_for_database_details(console, env_details).await
}

/// `askForApplicationDetails()`.
async fn ask_for_application_details(console: &mut Console, env_details: &mut EnvDetails) -> laravel::Result<()> {
    update_text_type_env(
        console,
        env_details,
        "APP_NAME",
        "Please enter the application name",
        &env_variable("APP_NAME", "Bagisto"),
    )
    .await?;

    update_text_type_env(
        console,
        env_details,
        "APP_URL",
        "Please enter the application URL",
        &env_variable("APP_URL", "http://localhost:8000"),
    )
    .await?;

    let timezone = console
        .ask("Please select the application timezone")
        .autocomplete(timezones())
        .default(env_variable("APP_TIMEZONE", ""))
        .await?;
    env_details.set("APP_TIMEZONE", timezone);

    let locales = supported_locales::options();
    let currencies = supported_currencies::options();

    update_choice_type_env(
        console,
        env_details,
        "APP_LOCALE",
        "Please select the default application locale",
        &locales,
    )
    .await?;

    update_choice_type_env(
        console,
        env_details,
        "APP_CURRENCY",
        "Please select the default currency",
        &currencies,
    )
    .await?;

    let default_locale = env_details.get("APP_LOCALE").unwrap_or_default().to_owned();
    env_details.allowed_locales = Some(
        multi_select_type_env(
            console,
            "Please choose the allowed locales for your channels",
            &locales,
            &default_locale,
        )
        .await?,
    );

    let default_currency = env_details.get("APP_CURRENCY").unwrap_or_default().to_owned();
    env_details.allowed_currencies = Some(
        multi_select_type_env(
            console,
            "Please choose the allowed currencies for your channels",
            &currencies,
            &default_currency,
        )
        .await?,
    );

    Ok(())
}

/// `askForDatabaseDetails()`.
async fn ask_for_database_details(console: &mut Console, env_details: &mut EnvDetails) -> laravel::Result<()> {
    let connection = console
        .choice("Please select the database connection", DATABASE_CONNECTIONS)
        .default("pgsql")
        .await?;

    // `SupportedDatabaseEnum::defaultPort()`.
    let default_port = "5432";

    let host = console
        .ask("Please enter the database host")
        .default(env_variable("DB_HOST", "127.0.0.1"))
        .required(true)
        .await?;

    let port = console
        .ask("Please enter the database port")
        .default(env_variable("DB_PORT", default_port))
        .required(true)
        .await?;

    let database = console
        .ask("Please enter the database name")
        .default(env_variable("DB_DATABASE", ""))
        .required(true)
        .await?;

    let prefix = console
        .ask("Please enter the database prefix")
        .default(env_variable("DB_PREFIX", ""))
        .placeholder("or press enter to continue")
        .validate(|value: &String| {
            if value.len() > 4 {
                return Err("The database prefix must be at most 4 characters long.");
            }

            if !value
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_')
            {
                return Err("The database prefix can only contain letters, numbers, and underscores.");
            }

            Ok(())
        })
        .await?;

    let username = console
        .ask("Please enter your database username")
        .default(env_variable("DB_USERNAME", ""))
        .required(true)
        .await?;

    let password = console.password("Please enter your database password").await?;

    if database.is_empty() || username.is_empty() {
        console.error("Please enter the database credentials.");

        return Ok(());
    }

    let details = [
        ("DB_CONNECTION", connection),
        ("DB_HOST", host),
        ("DB_PORT", port),
        ("DB_DATABASE", database),
        ("DB_PREFIX", prefix),
        ("DB_USERNAME", username),
        ("DB_PASSWORD", password),
    ];

    for (key, value) in details {
        if php_truthy(&value) {
            env_details.set(key, value);
        }
    }

    Ok(())
}

/// `askForAdminDetails()`.
async fn ask_for_admin_details(
    console: &mut Console,
    env_details: &EnvDetails,
    demo_samples: bool,
) -> laravel::Result<()> {
    let admin_name = console
        .ask("Enter the name of the admin user")
        .default("Example")
        .required(true)
        .await?;

    let admin_email = console
        .ask("Enter the email address of the admin user")
        .default("admin@example.com")
        .validate(|value: &String| {
            if is_valid_email(value) {
                Ok(())
            } else {
                Err("The email address you entered is not valid please try again.")
            }
        })
        .await?;

    let admin_password = console
        .ask("Configure the password for the admin user")
        .default("admin123")
        .required(true)
        .validate(|value: &String| {
            if value.len() < 6 {
                Err("The password must be at least 6 characters.")
            } else {
                Ok(())
            }
        })
        .await?;

    let sample_product = console
        .choice(
            "Please select if you want some sample products after installation.",
            [
                Choice::new("true".to_owned(), "true").hint("The action will create products after installation."),
                Choice::new("false".to_owned(), "false"),
            ],
        )
        .default("false".to_owned())
        .await?;

    let result: laravel::Result<()> = async {
        database_manager::create_admin_user(
            Some(admin_name.clone()),
            Some(admin_email.clone()),
            Some(admin_password.clone()),
        )
        .await;

        if sample_product == "true" || demo_samples {
            install_sample_products(console, env_details).await?;
        }

        finalize_installation(console, &admin_email, &admin_password).await
    }
    .await;

    if let Err(error) = result {
        console.error(error.to_string());
    }

    Ok(())
}

/// `installSampleProducts()`.
async fn install_sample_products(console: &mut Console, env_details: &EnvDetails) -> laravel::Result<()> {
    console.warn("Step: Seeding sample product data. Please Wait...");

    console.info(
        "Seeding time depends on the number of locales selected. This process may take up to 2 minutes to complete.",
    );

    database_manager::seed_sample_products(&seeder_configuration(env_details)).await;

    console.info("Now Indexing data...");

    artisan::call(console, &["indexer:index", "--mode=full"]).await?;

    console.success("Sample product data seeded successfully.");

    Ok(())
}

/// `finalizeInstallation($adminEmail, $adminPassword)`.
async fn finalize_installation(console: &mut Console, admin_email: &str, admin_password: &str) -> laravel::Result<()> {
    tokio::fs::write(
        laravel::config().app.storage_path("installed"),
        "Bagisto is successfully installed.",
    )
    .await?;

    console.info("-----------------------------");
    console.info("Congratulations!");
    console.info("The installation has been finished and you can now use Bagisto.");
    console.info(format!(
        "Go to {}/{} and authenticate with:",
        get_env_variable("APP_URL", None).unwrap_or_default(),
        env_variable("APP_ADMIN_URL", "admin")
    ));
    console.info(format!("Email: {admin_email}"));
    console.info(format!("Password: {admin_password}"));
    console.info("Cheers!");

    BagistoInstalled.dispatch().await?;

    Ok(())
}

/// `updateTextTypeEnv($key, $question, $defaultValue)`.
async fn update_text_type_env(
    console: &mut Console,
    env_details: &mut EnvDetails,
    key: &'static str,
    question: &str,
    default_value: &str,
) -> laravel::Result<()> {
    let input = console.ask(question).default(default_value).required(true).await?;

    let value = if php_truthy(&input) {
        input
    } else {
        default_value.to_owned()
    };

    env_details.set(key, value);

    Ok(())
}

/// `updateChoiceTypeEnv($key, $question, $choices)`: a menu of the labels, defaulting to the
/// `.env`'s value.
async fn update_choice_type_env(
    console: &mut Console,
    env_details: &mut EnvDetails,
    key: &'static str,
    question: &str,
    choices: &[(&'static str, String)],
) -> laravel::Result<()> {
    let current = env_variable(key, "");

    let options: Vec<Choice<String>> = choices
        .iter()
        .map(|(code, label)| Choice::new((*code).to_owned(), label.clone()))
        .collect();

    let mut prompt = console.choice(question, options);

    if choices.iter().any(|(code, _)| *code == current) {
        prompt = prompt.default(current);
    }

    let choice = prompt.await?;

    env_details.set(key, choice);

    Ok(())
}

/// `updateMultiSelectTypeEnv($key, $question, $choices, $defaultChoice)`: the chosen codes after
/// the default one, or every code when `All` is chosen.
async fn multi_select_type_env(
    console: &mut Console,
    question: &str,
    choices: &[(&'static str, String)],
    default_choice: &str,
) -> laravel::Result<Vec<String>> {
    let options: Vec<Choice<String>> = std::iter::once(Choice::new("all".to_owned(), "All".to_owned()))
        .chain(
            choices
                .iter()
                .map(|(code, label)| Choice::new((*code).to_owned(), label.clone())),
        )
        .collect();

    let selected = console.multiselect(question, options).await?;

    let others: Vec<String> = if selected.iter().any(|code| code == "all") {
        choices.iter().map(|(code, _)| (*code).to_owned()).collect()
    } else {
        selected
    };

    let mut allowed = vec![default_choice.to_owned()];

    for code in others {
        if code != default_choice && code != "all" && !allowed.contains(&code) {
            allowed.push(code);
        }
    }

    Ok(allowed)
}

/// `updateEnvVariables()`: the answers given into the `.env`, the database ones in quotes. The
/// application connects through `DATABASE_URL`, which is written from the database answers too.
fn update_env_variables(env_details: &EnvDetails) -> laravel::Result<()> {
    for (key, value) in &env_details.values {
        if !FILLABLE_ENV_VARIABLES.contains(key) {
            continue;
        }

        update_env_variable(key, value.trim_matches('"'), key.starts_with("DB_"))?;
    }

    if let Some(connection) = env_details.get("DB_CONNECTION") {
        let detail = |key: &str| env_details.get(key).unwrap_or_default().trim_matches('"').to_owned();

        let url = database_url(
            connection,
            &detail("DB_HOST"),
            &detail("DB_PORT"),
            &detail("DB_DATABASE"),
            &detail("DB_USERNAME"),
            &detail("DB_PASSWORD"),
        );

        update_env_variable("DATABASE_URL", &url, false)?;
    }

    Ok(())
}

/// `loadEnvConfigs()`.
async fn load_env_configs(console: &mut Console) -> laravel::Result<()> {
    console.warn("Step: Loading configurations...");

    environment_manager::load_env_configs()?;

    if database_manager::check_database_connection().await {
        console.info("Database connection established successfully.");

        console.info("Configuration loaded successfully.");
    }

    Ok(())
}

/// `wipeAndMigrate()`: drop every table and migrate, wiping first because `migrate:fresh` on its
/// own does not clear a database that carries a table prefix.
async fn wipe_and_migrate(console: &mut Console) -> laravel::Result<()> {
    artisan::call(console, &["db:wipe", "--force"]).await?;

    artisan::call(console, &["migrate:fresh", "--force"]).await
}

/// `getTimezones()`: every timezone identifier, sorted.
fn timezones() -> Vec<String> {
    let mut timezones: Vec<String> = laravel::time::tz::db()
        .available()
        .map(|name| name.to_string())
        .collect();

    timezones.sort();
    timezones.dedup();

    timezones
}

/// `getSeederConfiguration()`.
fn seeder_configuration(env_details: &EnvDetails) -> InstallParameters {
    let mut params = InstallParameters::new(
        &env_details
            .get("APP_LOCALE")
            .map_or_else(|| env_variable("APP_LOCALE", "en"), str::to_owned),
        &env_details
            .get("APP_CURRENCY")
            .map_or_else(|| env_variable("APP_CURRENCY", "USD"), str::to_owned),
    );

    params.allowed_locales = env_details
        .allowed_locales
        .clone()
        .unwrap_or_else(|| vec![env_variable("APP_LOCALE", "en")]);

    params.allowed_currencies = env_details
        .allowed_currencies
        .clone()
        .unwrap_or_else(|| vec![env_variable("APP_CURRENCY", "USD")]);

    params
}

/// `askToExploreCloudHosting()`.
async fn ask_to_explore_cloud_hosting(console: &mut Console) -> laravel::Result<()> {
    if !console
        .confirm("Would you like to explore managed Bagisto Cloud hosting?")
        .default(true)
        .await?
    {
        return Ok(());
    }

    let cloud_url = "https://bagisto.com/en/cloud/";

    let command_line = if cfg!(target_os = "macos") {
        vec!["open", cloud_url]
    } else if cfg!(target_os = "windows") {
        vec!["cmd", "/C", "start", cloud_url]
    } else if cfg!(target_os = "linux") {
        vec!["xdg-open", cloud_url]
    } else {
        return Ok(());
    };

    // `exec()` ignores whether the browser opened.
    let _ = Process::new(command_line).run().await;

    Ok(())
}

/// `ComposerEvents::postCreateProject()`: the on-boarding message.
fn post_create_project(console: &mut Console) {
    for line in ON_BOARDING_ART.lines() {
        console.line(line);
    }

    console.new_line();

    for line in ON_BOARDING_WELCOME {
        console.markup(line);
    }

    console.new_line();
    console.line(ON_BOARDING_FOOTER);
    console.new_line();
}

/// `getEnvVariable($key, $default)`.
fn env_variable(key: &str, default: &str) -> String {
    get_env_variable(key, Some(default)).unwrap_or_default()
}

/// A string PHP treats as true: neither empty nor `"0"`.
fn php_truthy(value: &str) -> bool {
    !value.is_empty() && value != "0"
}

/// `filter_var($value, FILTER_VALIDATE_EMAIL)`, for the address forms an installer is given: a
/// local part and a dotted domain, without spaces.
fn is_valid_email(value: &str) -> bool {
    let Some((local, domain)) = value.rsplit_once('@') else {
        return false;
    };

    !local.is_empty()
        && !local.contains('@')
        && !value.chars().any(char::is_whitespace)
        && domain.contains('.')
        && domain
            .split('.')
            .all(|label| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-'))
}
