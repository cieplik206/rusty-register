use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        "ALTER TABLE shipments ADD COLUMN external_reference text, ADD COLUMN service text,
         ADD COLUMN tracking_url text, ADD COLUMN dispatched_at timestamptz, ADD COLUMN delivered_at timestamptz,
         ADD CONSTRAINT rr_reference UNIQUE(order_id,external_reference)",
        "CREATE TABLE rr_fulfillment_steps(id bigserial PRIMARY KEY,order_id integer NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
         stage text NOT NULL, reference text NOT NULL,shipment_id integer REFERENCES shipments(id),
         occurred_at timestamptz NOT NULL DEFAULT clock_timestamp(), UNIQUE(order_id,reference))",
        "CREATE TABLE rr_preparations(id bigserial PRIMARY KEY,order_id integer NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
         reference text NOT NULL,carrier text NOT NULL,tracking_number text NOT NULL,tracking_url text,service text,
         shipment_id integer UNIQUE REFERENCES shipments(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
         UNIQUE(order_id,reference),UNIQUE(order_id,carrier,tracking_number))",
        "CREATE TRIGGER rr_steps AFTER INSERT OR UPDATE OR DELETE ON rr_fulfillment_steps FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()",
        "CREATE TRIGGER rr_preparations AFTER INSERT OR UPDATE OR DELETE ON rr_preparations FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()",
        "CREATE FUNCTION rr_capture_document_line() RETURNS trigger LANGUAGE plpgsql AS $$
         DECLARE oid bigint; ch bigint; item bigint;
         BEGIN
           FOR item IN SELECT DISTINCT unnest(ARRAY[OLD.order_item_id,NEW.order_item_id]) LOOP
             SELECT o.id,o.channel_id INTO oid,ch FROM orders o JOIN order_items i ON i.order_id=o.id WHERE i.id=item;
             PERFORM rr_touch_resource('order',oid,ch,'order.updated');
           END LOOP;
           RETURN NULL;
         END $$",
        "CREATE TRIGGER rr_shipment_lines AFTER INSERT OR UPDATE OR DELETE ON shipment_items FOR EACH ROW EXECUTE FUNCTION rr_capture_document_line()",
        "CREATE TRIGGER rr_refund_lines AFTER INSERT OR UPDATE OR DELETE ON refund_items FOR EACH ROW EXECUTE FUNCTION rr_capture_document_line()",
        "CREATE TRIGGER rr_invoice_lines AFTER INSERT OR UPDATE OR DELETE ON invoice_items FOR EACH ROW EXECUTE FUNCTION rr_capture_document_line()",
        r#"CREATE VIEW rr_fulfillment AS SELECT o.id AS order_id,
            CASE WHEN o.status='canceled' THEN 'canceled'
              WHEN f.all_issued AND f.issued>0 AND f.issued=f.delivered THEN 'delivered'
              WHEN f.all_issued AND f.issued>0 AND f.issued=f.dispatched THEN 'dispatched'
              ELSE (SELECT stage FROM rr_fulfillment_steps WHERE order_id=o.id AND shipment_id IS NULL ORDER BY id DESC LIMIT 1)
            END AS stage FROM orders o
            LEFT JOIN LATERAL (
                SELECT count(*) AS issued,count(dispatched_at) AS dispatched,count(delivered_at) AS delivered,
                NOT EXISTS(SELECT 1 FROM order_items i WHERE i.order_id=o.id AND parent_id IS NULL
                    AND coalesce(i.type,'simple') NOT IN ('virtual','downloadable','booking')
                    AND qty_ordered>coalesce(qty_canceled,0)+coalesce(qty_shipped,0)) AS all_issued
                FROM shipments WHERE order_id=o.id
            ) f ON true"#,
    ]{tx.query(sql).statement().await?;}
    Ok(())
}
