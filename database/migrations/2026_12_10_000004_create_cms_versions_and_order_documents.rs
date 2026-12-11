use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cms_page_versions", |t| {
            t.increments("id");
            t.integer("cms_page_id").unsigned();
            t.string("locale");
            t.integer("number").unsigned();
            t.string("status");
            t.jsonb("content");
            t.timestamp("published_at").nullable();
            t.unique(["cms_page_id", "locale", "number"]);
            t.index(["cms_page_id", "locale", "status"]);
            t.foreign(["cms_page_id"])
                .references("cms_pages", ["id"])
                .cascade_on_delete();
        })
        .await?;
    tx.schema()
        .create("cms_document_roles", |t| {
            t.increments("id");
            t.integer("channel_id").unsigned();
            t.integer("cms_page_id").unsigned();
            t.string("role");
            t.boolean("required_at_checkout").default("false");
            t.unique(["channel_id", "role"]);
            t.foreign(["channel_id"])
                .references("channels", ["id"])
                .cascade_on_delete();
            t.foreign(["cms_page_id"])
                .references("cms_pages", ["id"])
                .restrict_on_delete();
        })
        .await?;
    tx.schema()
        .create("cart_document_acceptances", |t| {
            t.increments("id");
            t.integer("cart_id").unsigned();
            t.string("locale");
            t.jsonb("version_ids");
            t.timestamp("accepted_at");
            t.unique(["cart_id"]);
            t.foreign(["cart_id"]).references("cart", ["id"]).cascade_on_delete();
        })
        .await?;
    tx.schema()
        .create("order_documents", |t| {
            t.increments("id");
            t.integer("order_id").unsigned();
            t.string("role");
            t.string("locale");
            t.integer("version_id").unsigned();
            t.integer("version_number").unsigned();
            t.jsonb("content");
            t.timestamp("accepted_at");
            t.unique(["order_id", "role"]);
            t.foreign(["order_id"]).references("orders", ["id"]).cascade_on_delete();
        })
        .await?;
    tx.query(
        "INSERT INTO cms_page_versions (cms_page_id, locale, number, status, content, published_at)
        SELECT DISTINCT ON (cms_page_id, locale) cms_page_id, locale, 1, 'published',
               jsonb_build_object('page_title', page_title, 'url_key', url_key, 'html_content', html_content,
                                  'meta_title', meta_title, 'meta_description', meta_description, 'meta_keywords', meta_keywords),
               CURRENT_TIMESTAMP
        FROM cms_page_translations ORDER BY cms_page_id, locale, id",
    )
    .statement()
    .await?;
    Ok(())
}
