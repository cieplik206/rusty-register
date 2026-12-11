// Ported from packages/Webkul/DataTransfer/src/Providers/../Database/Migrations/2024_01_11_154640_create_imports_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("imports", |table| {
            table.increments("id");
            table.string("state").default("pending");
            table.boolean("process_in_queue").default(true);
            table.string("type");
            table.string("action");
            table.string("validation_strategy");
            table.integer("allowed_errors").default("0");
            table.integer("processed_rows_count").default("0");
            table.integer("invalid_rows_count").default("0");
            table.integer("errors_count").default("0");
            table.jsonb("errors").nullable();
            table.string("field_separator");
            table.string("file_path");
            table.string("images_directory_path").nullable();
            table.string("error_file_path").nullable();
            table.jsonb("summary").nullable();
            table.date_time("started_at").precision(0).nullable();
            table.date_time("completed_at").precision(0).nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
