use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("consent_preferences", |t| {
            t.increments("id");
            t.integer("channel_id").unsigned();
            t.string("subject");
            t.string("purpose");
            t.unique(["channel_id", "subject", "purpose"]);
            t.foreign(["channel_id"])
                .references("channels", ["id"])
                .cascade_on_delete();
        })
        .await?;
    tx.schema()
        .create("consent_decisions", |t| {
            t.increments("id");
            t.integer("preference_id").unsigned();
            t.string("version");
            t.boolean("granted");
            t.timestamp("decided_at");
            t.index(["preference_id", "id"]);
            t.foreign(["preference_id"])
                .references("consent_preferences", ["id"])
                .cascade_on_delete();
        })
        .await
}
