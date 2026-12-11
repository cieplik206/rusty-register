//! Port of Laravel's `Illuminate\Database\Console\WipeCommand` (`db:wipe`), which Laravel for Rust
//! does not ship and `bagisto:install` runs before migrating.

use laravel::console::{Console, command};
use laravel::db::AssertSqlSafe;
use laravel::db::{self, Connection};

use super::confirmable::confirm_to_proceed;

/// Drop all tables, views, and types
#[command("db:wipe")]
async fn wipe(
    /// The database connection to use
    #[arg(long)]
    database: Option<String>,
    /// Drop all tables and views
    #[arg(long)]
    drop_views: bool,
    /// Drop all tables and types (Postgres only)
    #[arg(long)]
    drop_types: bool,
    /// Force the operation to run when in production
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    if !confirm_to_proceed(console, "Application In Production", force).await? {
        return Ok(1);
    }

    let connection = match &database {
        Some(name) => db::connection(name)?,
        None => db::default_connection()?,
    };

    if drop_views {
        drop_all_views(&connection).await?;

        console.info("Dropped all views successfully.");
    }

    drop_all_tables(&connection).await?;

    console.info("Dropped all tables successfully.");

    if drop_types {
        drop_all_types(&connection).await?;

        console.info("Dropped all types successfully.");
    }

    db::manager().disconnect(connection.name());

    Ok(0)
}

/// `Schema::dropAllTables()`: every table of the connection's schemas, with foreign key checks off.
async fn drop_all_tables(connection: &Connection) -> laravel::Result<()> {
    let tables = names(
        connection,
        "SELECT quote_ident(schemaname) || '.' || quote_ident(tablename) AS name FROM pg_tables \
         WHERE schemaname = ANY(current_schemas(false)) AND tablename <> 'spatial_ref_sys'",
    )
    .await?;

    if tables.is_empty() {
        return Ok(());
    }

    let statement = format!("DROP TABLE {} CASCADE", tables.join(", "));

    connection
        .schema()
        .without_foreign_key_constraints(async |tx| {
            tx.query(AssertSqlSafe(statement)).statement().await?;

            Ok(())
        })
        .await
}

/// `Schema::dropAllViews()`.
async fn drop_all_views(connection: &Connection) -> laravel::Result<()> {
    let views = names(
        connection,
        "SELECT quote_ident(schemaname) || '.' || quote_ident(viewname) AS name FROM pg_views \
         WHERE schemaname = ANY(current_schemas(false))",
    )
    .await?;

    if views.is_empty() {
        return Ok(());
    }

    connection
        .query(AssertSqlSafe(format!("DROP VIEW {} CASCADE", views.join(", "))))
        .statement()
        .await?;

    Ok(())
}

/// `Schema::dropAllTypes()`: the types and domains of the connection's schemas.
async fn drop_all_types(connection: &Connection) -> laravel::Result<()> {
    let types = names(
        connection,
        "SELECT quote_ident(n.nspname) || '.' || quote_ident(t.typname) AS name FROM pg_type t \
         JOIN pg_namespace n ON n.oid = t.typnamespace \
         LEFT JOIN pg_class c ON c.oid = t.typrelid \
         WHERE n.nspname = ANY(current_schemas(false)) AND (t.typrelid = 0 OR c.relkind = 'c') \
         AND NOT EXISTS (SELECT 1 FROM pg_type el WHERE el.oid = t.typelem AND el.typarray = t.oid) \
         AND t.typtype IN ('e', 'c', 'r', 'm', 'b') \
         AND NOT EXISTS (SELECT 1 FROM pg_depend d WHERE d.objid = t.oid AND d.deptype = 'e')",
    )
    .await?;

    if !types.is_empty() {
        connection
            .query(AssertSqlSafe(format!("DROP TYPE {} CASCADE", types.join(", "))))
            .statement()
            .await?;
    }

    let domains = names(
        connection,
        "SELECT quote_ident(n.nspname) || '.' || quote_ident(t.typname) AS name FROM pg_type t \
         JOIN pg_namespace n ON n.oid = t.typnamespace \
         WHERE n.nspname = ANY(current_schemas(false)) AND t.typtype = 'd' \
         AND NOT EXISTS (SELECT 1 FROM pg_depend d WHERE d.objid = t.oid AND d.deptype = 'e')",
    )
    .await?;

    if !domains.is_empty() {
        connection
            .query(AssertSqlSafe(format!("DROP DOMAIN {} CASCADE", domains.join(", "))))
            .statement()
            .await?;
    }

    Ok(())
}

/// The quoted names a listing query returns in its `name` column.
async fn names(connection: &Connection, sql: &'static str) -> laravel::Result<Vec<String>> {
    let rows = connection.query(sql).use_write_connection().select().await?;

    rows.iter().map(|row| row.try_get::<String>("name")).collect()
}
