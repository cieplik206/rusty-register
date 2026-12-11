use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("product_images", |table| {
            table.index(["path", "id"]).name("product_images_path_id_idx");
        })
        .await
}
