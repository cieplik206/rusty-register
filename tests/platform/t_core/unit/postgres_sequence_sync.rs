//! Port of `Core/tests/Unit/PostgresSequenceSyncTest.php`.
//!
//! Pest skips every case unless the database is PostgreSQL ("Sequences are a PostgreSQL concern;
//! AUTO_INCREMENT needs no sync."); each test here returns before doing anything on another
//! driver. The trait's `syncPostgresSequences($tables)` is `postgres_sequences::sync`, with an
//! empty list for every sequence. The Rust schema has no table prefix.

use app::support::core::postgres_sequences;
use laravel::db::AssertSqlSafe;
use laravel::db::{self, Driver};
use laravel::testing::prelude::*;

/// `! SupportedDatabaseEnum::isPostgres()`.
fn is_not_postgres() -> laravel::Result<bool> {
    Ok(db::default_connection()?.driver() != Driver::Postgres)
}

/// The id a sequence would hand out next.
async fn next_sequence_value(sequence: &str) -> laravel::Result<i64> {
    let row = db::default_connection()?
        .query(AssertSqlSafe(format!(
            "SELECT CASE WHEN is_called THEN last_value + 1 ELSE last_value END AS value FROM {sequence}"
        )))
        .select_one()
        .await?
        .expect("a sequence has a row");

    row.try_get::<i64>("value")
}

/// The qualified name of the sequence behind a table's id column.
async fn sequence_behind(table: &str) -> laravel::Result<String> {
    let id = "id";
    let row = db::query!("SELECT pg_get_serial_sequence({table}, {id}) AS name")
        .select_one()
        .await?
        .expect("the query returns a row");

    row.try_get::<String>("name")
}

/// Every sequence owned by a table column, read from the catalogue, as (table, column).
async fn owned_sequence_columns() -> laravel::Result<Vec<(String, String)>> {
    let rows = db::query!(
        "SELECT owner_table.relname AS table_name, owner_column.attname AS column_name
        FROM pg_class AS sequence_class
        JOIN pg_depend AS ownership
            ON ownership.objid = sequence_class.oid
            AND ownership.classid = 'pg_class'::regclass
            AND ownership.deptype IN ('a', 'i')
        JOIN pg_class AS owner_table
            ON owner_table.oid = ownership.refobjid
        JOIN pg_attribute AS owner_column
            ON owner_column.attrelid = owner_table.oid
            AND owner_column.attnum = ownership.refobjsubid
        JOIN pg_namespace AS sequence_schema
            ON sequence_schema.oid = sequence_class.relnamespace
        WHERE sequence_class.relkind = 'S'
            AND owner_table.relkind = 'r'
            AND sequence_schema.nspname = 'public'"
    )
    .select()
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok((
                row.try_get::<String>("table_name")?,
                row.try_get::<String>("column_name")?,
            ))
        })
        .collect()
}

/// The tables whose sequence would hand out an id that is already taken.
async fn tables_with_exhausted_sequence() -> laravel::Result<Vec<String>> {
    let mut exhausted = Vec::new();

    for (table_name, column_name) in owned_sequence_columns().await? {
        let sequence = db::query!("SELECT pg_get_serial_sequence({table_name}, {column_name}) AS name")
            .select_one()
            .await?
            .and_then(|row| row.try_get::<Option<String>>("name").ok().flatten());

        let Some(sequence) = sequence else {
            continue;
        };

        let max_id = db::default_connection()?
            .query(AssertSqlSafe(format!(
                "SELECT COALESCE(MAX(\"{column_name}\"), 0)::bigint AS value FROM \"{table_name}\""
            )))
            .select_one()
            .await?
            .map(|row| row.try_get::<i64>("value"))
            .transpose()?
            .unwrap_or(0);

        if next_sequence_value(&sequence).await? <= max_id {
            exhausted.push(table_name);
        }
    }

    Ok(exhausted)
}

// ============================================================================
// Resolving A Sequence To Its Owner
// ============================================================================

#[laravel::test]
async fn should_resolve_a_sequence_to_the_table_that_owns_it_not_one_whose_name_contains_it(
    _app: Application,
) -> laravel::Result<()> {
    if is_not_postgres()? {
        return Ok(());
    }

    db::query!("CREATE TABLE decoy_zz_sequence_owner (id serial PRIMARY KEY)")
        .statement()
        .await?;
    db::query!("CREATE TABLE zz_sequence_owner (id serial PRIMARY KEY)")
        .statement()
        .await?;
    db::query!("INSERT INTO zz_sequence_owner (id) SELECT generate_series(1, 5)")
        .statement()
        .await?;

    let sequence = sequence_behind("zz_sequence_owner").await?;

    postgres_sequences::sync(&[]).await?;

    let next = next_sequence_value(&sequence).await?;

    db::query!("DROP TABLE zz_sequence_owner").statement().await?;
    db::query!("DROP TABLE decoy_zz_sequence_owner").statement().await?;

    assert_eq!(next, 6);
    Ok(())
}

// ============================================================================
// Syncing Every Sequence
// ============================================================================

#[laravel::test]
async fn should_leave_no_sequence_handing_out_an_id_that_is_already_taken(_app: Application) -> laravel::Result<()> {
    if is_not_postgres()? {
        return Ok(());
    }

    postgres_sequences::sync(&[]).await?;

    let exhausted = tables_with_exhausted_sequence().await?;

    assert!(exhausted.is_empty(), "{exhausted:?}");
    Ok(())
}

// ============================================================================
// Syncing Named Tables
// ============================================================================

#[laravel::test]
async fn should_not_move_a_sequence_backwards_when_it_is_already_ahead(_app: Application) -> laravel::Result<()> {
    if is_not_postgres()? {
        return Ok(());
    }

    let sequence = sequence_behind("categories").await?;

    let original = next_sequence_value(&sequence).await?;

    db::default_connection()?
        .query(AssertSqlSafe(format!("SELECT setval('{sequence}', 100000, false)")))
        .statement()
        .await?;

    postgres_sequences::sync(&["categories"]).await?;

    let next = next_sequence_value(&sequence).await?;

    db::default_connection()?
        .query(AssertSqlSafe(format!("SELECT setval('{sequence}', {original}, false)")))
        .statement()
        .await?;

    assert_eq!(next, 100000);
    Ok(())
}
