use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        "CREATE TABLE rr_return_events(id bigserial PRIMARY KEY,order_id integer NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
         rma_id integer NOT NULL,kind text NOT NULL,reference text,decision text,status_id integer,
         line_id integer,rma_item_id integer,item_id integer,qty integer,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
         UNIQUE(order_id,kind,reference))",
        "CREATE INDEX rr_return_history ON rr_return_events(rma_id,id)",
        "CREATE TRIGGER rr_return_events AFTER INSERT OR UPDATE OR DELETE ON rr_return_events FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()",
        "CREATE FUNCTION rr_rma_history() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
            IF TG_OP='INSERT' OR OLD.rma_status_id IS DISTINCT FROM NEW.rma_status_id THEN
              INSERT INTO rr_return_events(order_id,rma_id,kind,status_id) VALUES(NEW.order_id,NEW.id,'status',NEW.rma_status_id);
            END IF;
            RETURN NULL;
         END $$",
        "CREATE TRIGGER rr_rma_history AFTER INSERT OR UPDATE OF rma_status_id ON rma FOR EACH ROW EXECUTE FUNCTION rr_rma_history()",
        "CREATE FUNCTION rr_rma_items() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
          PERFORM rr_touch_resource('order',o.id,o.channel_id,'order.updated')
           FROM rma r JOIN orders o ON o.id=r.order_id WHERE r.id IN (OLD.rma_id,NEW.rma_id);
          RETURN NULL;
         END $$",
        "CREATE TRIGGER rr_rma_items AFTER INSERT OR UPDATE OR DELETE ON rma_items FOR EACH ROW EXECUTE FUNCTION rr_rma_items()",
        "CREATE FUNCTION rr_rma_dictionary() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
          IF TG_TABLE_NAME='rma_reasons' THEN
            PERFORM rr_touch_resource('order',o.id,o.channel_id,'order.updated') FROM orders o
              WHERE EXISTS(SELECT 1 FROM rma r JOIN rma_items i ON i.rma_id=r.id WHERE r.order_id=o.id AND i.rma_reason_id=NEW.id);
          ELSE
            PERFORM rr_touch_resource('order',o.id,o.channel_id,'order.updated') FROM orders o
              WHERE EXISTS(SELECT 1 FROM rma r WHERE r.order_id=o.id AND r.rma_status_id=NEW.id);
          END IF;
          RETURN NULL;
         END $$",
        "CREATE TRIGGER rr_rma_reason AFTER UPDATE OF title ON rma_reasons FOR EACH ROW EXECUTE FUNCTION rr_rma_dictionary()",
        "CREATE TRIGGER rr_rma_status AFTER UPDATE OF title ON rma_statuses FOR EACH ROW EXECUTE FUNCTION rr_rma_dictionary()",
    ] {tx.query(sql).statement().await?;}
    Ok(())
}
