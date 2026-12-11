//! Port of `packages/Webkul/Marketing/src/Console/Commands/EmailsCommand.php`.

use laravel::console::command;

/// Process campaigns and send emails to the subscribed customers.
#[command("campaign:process")]
async fn campaign_process() -> laravel::Result<()> {
    crate::marketing::campaigns::process().await
}
