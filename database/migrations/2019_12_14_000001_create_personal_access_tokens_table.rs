// Ported from database/migrations/2019_12_14_000001_create_personal_access_tokens_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("personal_access_tokens", |table| {
            table.id();
            table.string("tokenable_type");
            table.big_integer("tokenable_id").unsigned();
            table.string("name");
            table.string("token").length(64);
            table.unique("token");
            table.text("abilities").nullable();
            table.timestamp("last_used_at").precision(0).nullable();
            table.timestamp("expires_at").precision(0).nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.index(["tokenable_type", "tokenable_id"]).name("personal_access_tokens_tokenable_type_tokenable_id_index");
        })
        .await?;

    Ok(())
}
