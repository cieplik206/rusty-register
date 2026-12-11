// Ported from database/migrations/2026_02_03_151924_create_sessions_table.php
//
// `last_activity` is a timestamp, as Laravel for Rust's database session driver stores it, where
// Laravel PHP keeps a Unix time integer. Each framework reads only its own sessions.
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // An application's own initial migrations may already have created this framework table...
    if tx.schema().has_table("sessions").await? {
        return Ok(());
    }

    tx.schema()
        .create("sessions", |table| {
            table.string("id");
            table.primary("id");
            table.big_integer("user_id").unsigned().nullable();
            table.index("user_id");
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.long_text("payload");
            table.timestamp("last_activity");
            table.index("last_activity");
        })
        .await?;

    Ok(())
}
