// Ported from database/migrations/2026_03_11_113926_create_agent_conversations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("agent_conversations", |table| {
            table.string("id").length(36);
            table.primary("id");
            table.big_integer("user_id").unsigned().nullable();
            table.string("title");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.index(["user_id", "updated_at"]).name("agent_conversations_user_id_updated_at_index");
        })
        .await?;

    tx.schema()
        .create("agent_conversation_messages", |table| {
            table.string("id").length(36);
            table.primary("id");
            table.string("conversation_id").length(36);
            table.index("conversation_id");
            table.big_integer("user_id").unsigned().nullable();
            table.string("agent");
            table.string("role").length(25);
            table.text("content");
            table.text("attachments");
            table.text("tool_calls");
            table.text("tool_results");
            table.text("usage");
            table.text("meta");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.index(["conversation_id", "user_id", "updated_at"]).name("conversation_index");
            table.index(["user_id"]).name("agent_conversation_messages_user_id_index");
        })
        .await?;

    Ok(())
}
