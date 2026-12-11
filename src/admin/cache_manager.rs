//! Port of `Webkul\Admin\Services\CacheManagerService`: the cache actions the configuration screen
//! offers, each running one console command or a list of them in order.

use laravel::cache;
use laravel::container::singleton;
use serde::Serialize;

use crate::fpc;
use crate::support::translator::trans;

/// An action key with the commands it runs, in order.
pub type CacheAction = (String, Vec<String>);

/// The cache actions, resolved by the cache management handler, so a test may swap in a service
/// offering other actions (the PHP suite binds an anonymous subclass).
#[derive(Debug, Clone)]
pub struct CacheManagerService {
    /// `$clearActions`: the actions clearing the application caches.
    pub clear_actions: Vec<CacheAction>,
    /// `$buildActions`: the actions building them.
    pub build_actions: Vec<CacheAction>,
    /// `$pageActions`: the actions on the full page cache, offered from its settings.
    pub page_actions: Vec<CacheAction>,
}

/// What `execute` answers with.
#[derive(Debug, Clone, Serialize)]
pub struct CacheActionResult {
    pub success: bool,
    pub message: String,
    pub output: String,
    pub command: String,
}

fn actions(actions: &[(&str, &[&str])]) -> Vec<CacheAction> {
    actions
        .iter()
        .map(|(key, commands)| {
            (
                (*key).to_owned(),
                commands.iter().map(|command| (*command).to_owned()).collect(),
            )
        })
        .collect()
}

impl Default for CacheManagerService {
    fn default() -> Self {
        Self {
            clear_actions: actions(&[
                ("clear-all", &["optimize:clear", "responsecache:clear"]),
                ("clear-config", &["config:clear"]),
                ("clear-cache", &["cache:clear"]),
                ("clear-compiled", &["clear-compiled"]),
                ("clear-events", &["event:clear"]),
                ("clear-routes", &["route:clear"]),
                ("clear-views", &["view:clear"]),
            ]),
            build_actions: actions(&[
                ("build-all", &["optimize"]),
                ("build-config", &["config:cache"]),
                ("build-routes", &["route:cache"]),
                ("build-views", &["view:cache"]),
            ]),
            page_actions: actions(&[("clear-page-cache", &["responsecache:clear"])]),
        }
    }
}

impl CacheManagerService {
    /// `getClearActions()`.
    pub fn clear_actions(&self) -> &[CacheAction] {
        &self.clear_actions
    }

    /// `getBuildActions()`.
    pub fn build_actions(&self) -> &[CacheAction] {
        &self.build_actions
    }

    /// `getPageActions()`.
    pub fn page_actions(&self) -> &[CacheAction] {
        &self.page_actions
    }

    /// `execute($action)`: runs the action's commands and answers with its own sentence, or a
    /// failure when the action is unknown or a command fails.
    pub async fn execute(&self, action: &str) -> CacheActionResult {
        let Some((_, commands)) = self
            .clear_actions
            .iter()
            .chain(&self.build_actions)
            .chain(&self.page_actions)
            .find(|(key, _)| key == action)
        else {
            return CacheActionResult {
                success: false,
                message: trans("admin::app.configuration.index.cache-management.invalid-action", &[]),
                output: String::new(),
                command: String::new(),
            };
        };

        let command = commands.join(" && php artisan ");

        let mut output = Vec::new();

        for each in commands {
            match call(each).await {
                Ok(printed) => output.push(printed),
                Err(error) => {
                    return CacheActionResult {
                        success: false,
                        message: trans(
                            "admin::app.configuration.index.cache-management.action-exception",
                            &[("message", &error.to_string())],
                        ),
                        output: error.to_string(),
                        command,
                    };
                }
            }
        }

        CacheActionResult {
            success: true,
            message: self.message(action, "success"),
            output: output
                .into_iter()
                .filter(|printed| !printed.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
                .trim()
                .to_owned(),
            command,
        }
    }

    /// `message($action, $outcome)`: the action's own sentence when it has one, else a message
    /// naming the action the way the button that ran it does.
    fn message(&self, action: &str, outcome: &str) -> String {
        let key = format!("admin::app.configuration.index.cache-management.results.{action}");

        if outcome == "success" {
            let result = trans(&key, &[]);

            if result != key {
                return result;
            }
        }

        trans(
            &format!("admin::app.configuration.index.cache-management.action-{outcome}"),
            &[("action", &label(action))],
        )
    }
}

/// `label($action)`: the name the configuration screen gives an action, else its own key.
fn label(action: &str) -> String {
    let key = format!("admin::app.configuration.index.cache-management.actions.{action}");

    let label = trans(&key, &[]);

    if label == key { action.to_owned() } else { label }
}

/// `Artisan::call($command)`, answering with what the command printed.
///
/// The application cache and the page cache are cleared in this process. The others clear or
/// build caches of PHP's own (the merged configuration, the route table, the event map, compiled
/// Blade views and class maps), which a compiled Rust application doesn't keep: they have nothing
/// to do and report what Laravel's commands print.
async fn call(command: &str) -> laravel::Result<String> {
    let printed = match command {
        "cache:clear" => {
            cache::flush().await?;
            "INFO  Application cache cleared successfully."
        }
        "responsecache:clear" => {
            fpc::clear().await?;
            "Response cache cleared!"
        }
        "optimize:clear" => {
            cache::flush().await?;
            "INFO  Clearing cached bootstrap files."
        }
        "config:clear" => "INFO  Configuration cache cleared successfully.",
        "clear-compiled" => "INFO  Compiled services and packages files removed successfully.",
        "event:clear" => "INFO  Cached events cleared successfully.",
        "route:clear" => "INFO  Route cache cleared successfully.",
        "view:clear" => "INFO  Compiled views cleared successfully.",
        "optimize" => "INFO  Caching framework bootstrap, configuration, and metadata.",
        "config:cache" => "INFO  Configuration cached successfully.",
        "route:cache" => "INFO  Routes cached successfully.",
        "view:cache" => "INFO  Blade templates cached successfully.",
        other => return Err(laravel::Error::msg(format!("Command \"{other}\" is not defined."))),
    };

    Ok(printed.to_owned())
}

/// The service the cache management handler resolves, so a test may swap in another.
#[singleton]
async fn cache_manager() -> laravel::Result<CacheManagerService> {
    Ok(CacheManagerService::default())
}
