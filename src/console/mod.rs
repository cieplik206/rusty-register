mod campaign_process;
mod confirmable;
mod db_wipe;
mod install_seed;
mod installer;
mod invoice_overdue_cron;
mod publish;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // `ProductServiceProvider::register`.
    schedule.command("indexer:index --type=price").daily_at("00:01");
    schedule.command("stock-alerts:check").every_fifteen_minutes();
    schedule.command("order-events:deliver").every_minute();
    schedule.command("reservations:reconcile").every_minute();
    schedule.command("rest:deliver").every_minute();
    schedule.command("rest:prune").daily();
    schedule.command("search-images:prune").daily_at("00:05");

    // `CoreServiceProvider::boot`.
    schedule.command("invoice:cron").daily_at("03:00");

    // `OmnibusServiceProvider::boot`.
    schedule.command("omnibus:snapshot-prices").every_fifteen_minutes();
    schedule.command("omnibus:purge-old-snapshots").daily();

    // `MarketingServiceProvider::boot`.
    schedule.command("campaign:process").daily();
}
