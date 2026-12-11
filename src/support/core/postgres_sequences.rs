//! Port of `Webkul\Core\Concerns\SyncsPostgresSequences`: PostgreSQL sequences do not advance past
//! rows inserted with explicit ids, so they are moved on after such inserts.

use laravel::db;
use laravel::db::AssertSqlSafe;

/// `syncPostgresSequences($tables)`: move the sequence behind each table's `id` past its rows,
/// never backwards; with no tables, every sequence a column of the public schema owns.
///
/// The framework's connections take no table prefix, so table names are used as given.
pub async fn sync(tables: &[&str]) -> laravel::Result<()> {
    if !tables.is_empty() {
        for table in tables {
            advance_sequence(table, "id").await?;
        }

        return Ok(());
    }

    for (table, column) in owned_sequence_columns().await? {
        advance_sequence(&table, &column).await?;
    }

    Ok(())
}

/// `syncAllTables()`: every sequence owned by a table column in the public schema, resolved
/// through the catalogue to exactly the column that feeds it.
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

/// `advanceSequence($table, $column)`: point the table's sequence at the value after its largest
/// id, never at a lower one. `pg_sequences` cannot report that position: its `last_value` is null
/// while `is_called` is false.
async fn advance_sequence(table: &str, column: &str) -> laravel::Result<()> {
    let sequence = db::query!("SELECT pg_get_serial_sequence({table}, {column}) AS name")
        .select_one()
        .await?
        .and_then(|row| row.try_get::<Option<String>>("name").ok().flatten())
        .filter(|name| !name.is_empty());

    let Some(sequence) = sequence else {
        return Ok(());
    };

    db::default_connection()?
        .query(AssertSqlSafe(format!(
            "SELECT setval(
                '{sequence}',
                GREATEST(
                    COALESCE((SELECT MAX(\"{column}\") FROM \"{table}\"), 0) + 1,
                    (
                        SELECT CASE WHEN is_called THEN last_value + 1 ELSE last_value END
                        FROM {sequence}
                    )
                ),
                false
            )"
        )))
        .statement()
        .await?;

    Ok(())
}
