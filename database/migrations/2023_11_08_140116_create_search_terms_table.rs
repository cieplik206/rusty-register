// Ported from packages/Webkul/Marketing/src/Providers/../Database/Migrations/2023_11_08_140116_create_search_terms_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("search_terms", |table| {
            table.increments("id");
            table.string("term");
            table.integer("results").default("0");
            table.integer("uses").default("0");
            table.string("redirect_url").nullable();
            table.boolean("display_in_suggested_terms").default(false);
            table.string("locale");
            table.integer("channel_id").unsigned();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("search_terms_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
