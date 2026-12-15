use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for statement in [
        "ALTER TABLE orders ADD COLUMN origin text NOT NULL DEFAULT 'unknown'
            CHECK(origin IN ('unknown','storefront','admin','integration','historical')),
            ADD COLUMN order_locale text,
            ADD COLUMN payment_fee numeric(18,4) NOT NULL DEFAULT 0 CHECK(payment_fee>=0),
            ADD COLUMN base_payment_fee numeric(18,4) NOT NULL DEFAULT 0 CHECK(base_payment_fee>=0)",
        "ALTER TABLE orders ALTER COLUMN origin SET DEFAULT 'integration'",
        "UPDATE orders SET origin='storefront', order_locale=c.locale FROM rr_api_carts c WHERE c.order_id=orders.id",
        "CREATE FUNCTION rr_order_origin() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
          IF current_setting('rusty_register.historical',true)='on' THEN NEW.origin:='historical'; END IF;
          RETURN NEW;
         END $$",
        "CREATE TRIGGER rr_order_origin BEFORE INSERT ON orders FOR EACH ROW EXECUTE FUNCTION rr_order_origin()",
        "CREATE INDEX rr_order_origin_page ON orders(channel_id,origin,created_at,id)",
        "CREATE INDEX rr_reserved_lines ON order_items(product_id,order_id) WHERE qty_reserved>0",
        "CREATE INDEX rr_order_events_by_order ON order_events(order_id,id)",
        "CREATE INDEX rr_transactions_by_order ON order_transactions(order_id,payment_method,transaction_id,id)",
        "CREATE TRIGGER rr_order_facts AFTER INSERT OR UPDATE OF payload,occurred_at,kind,order_id OR DELETE ON order_events
            FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()",
        "CREATE TRIGGER rr_order_comments AFTER INSERT OR UPDATE OR DELETE ON order_comments
            FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()",
        "CREATE FUNCTION rr_reservation_detail() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
           IF TG_OP='UPDATE' AND (OLD.qty_reserved,OLD.order_id,OLD.parent_id,OLD.product_id)
               IS NOT DISTINCT FROM (NEW.qty_reserved,NEW.order_id,NEW.parent_id,NEW.product_id) THEN RETURN NULL; END IF;
           IF TG_OP<>'INSERT' AND OLD.qty_reserved>0 THEN
             PERFORM rr_touch_resource('availability',OLD.product_id,channel_id,'availability.changed') FROM orders WHERE id=OLD.order_id;
           END IF;
           IF TG_OP<>'DELETE' AND NEW.qty_reserved>0 THEN
             PERFORM rr_touch_resource('availability',NEW.product_id,channel_id,'availability.changed') FROM orders WHERE id=NEW.order_id;
           END IF;
           RETURN NULL;
         END $$",
        "CREATE TRIGGER rr_reservation_detail AFTER INSERT OR DELETE OR UPDATE OF qty_reserved,order_id,parent_id,product_id
         ON order_items FOR EACH ROW EXECUTE FUNCTION rr_reservation_detail()",
        "CREATE FUNCTION rr_reserved_order_change() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
           IF (OLD.origin,OLD.channel_id) IS DISTINCT FROM (NEW.origin,NEW.channel_id) THEN
             PERFORM rr_touch_resource('availability',product_id,OLD.channel_id,'availability.changed')
               FROM order_items WHERE order_id=NEW.id AND qty_reserved>0;
             IF OLD.channel_id IS DISTINCT FROM NEW.channel_id THEN
               PERFORM rr_touch_resource('availability',product_id,NEW.channel_id,'availability.changed')
                 FROM order_items WHERE order_id=NEW.id AND qty_reserved>0;
             END IF;
           END IF;
           RETURN NULL;
         END $$",
        "CREATE TRIGGER rr_reserved_order_change AFTER UPDATE OF origin,channel_id ON orders FOR EACH ROW EXECUTE FUNCTION rr_reserved_order_change()",
        // Gateway amounts are in the base currency. External confirmations represent a full
        // receipt when a gateway hasn't already posted one. Never add both sources together.
        r#"CREATE VIEW rr_payment_entries AS
        WITH gateway AS NOT MATERIALIZED (
          SELECT t.order_id,'txn_'||t.id AS id,t.transaction_id AS operator_id,t.payment_method AS method,
            t.type AS operation,t.status,t.amount AS base_amount,
            CASE WHEN o.base_currency_code=o.order_currency_code OR o.base_grand_total IS NULL THEN t.amount
                 ELSE t.amount*o.grand_total/nullif(o.base_grand_total,0) END AS amount,
            t.created_at,coalesce(t.updated_at,t.created_at) AS confirmed_at,
            lower(coalesce(t.type,'')) IN ('refund','refunds','chargeback') AS refund,
            coalesce(t.amount>0 AND t.transaction_id<>'' AND (lower(t.status) IN
              ('paid','success','completed','captured','settled','payment_captured')
              OR (lower(t.status)='refunded' AND lower(t.type) IN ('refund','refunds','chargeback'))),false) AS successful,
            t.data->>'original_transaction_id' AS original_id
          FROM order_transactions t JOIN orders o ON o.id=t.order_id
        ), ranked AS (
          SELECT g.*,row_number() OVER (PARTITION BY order_id,method,operator_id,refund ORDER BY successful DESC,created_at,id) AS n
          FROM gateway g
        ), reported AS (
          SELECT e.order_id,'ext_'||e.id AS id,e.payload->>'reference' AS reference,e.payload->'facts' AS facts,
                 e.occurred_at AS confirmed_at,e.payload->>'topic'='refund.completed' AS refund,
                 (e.payload->'facts'->>'amount')::numeric AS amount,
                 row_number() OVER (PARTITION BY order_id,e.payload->>'topic' ORDER BY e.id) AS n
          FROM order_events e JOIN orders o ON o.id=e.order_id
          WHERE e.kind='external' AND e.payload->>'topic' IN ('payment.confirmed','refund.completed')
            AND e.payload->'facts'->>'currency'=o.order_currency_code
            AND e.payload->'facts'->>'amount' ~ '^[0-9]+([.][0-9]+)?$'
        )
        SELECT order_id,id,operator_id,method,operation,status,base_amount,amount,created_at,
               CASE WHEN successful THEN confirmed_at END AS confirmed_at,refund,successful AND n=1 AS counted,
               original_id,NULL::text AS reference
        FROM ranked
        UNION ALL
        SELECT r.order_id,r.id,r.facts->>'transaction_id',r.facts->>'method',
               CASE WHEN r.refund THEN 'refund' ELSE 'payment' END,'confirmed',
               CASE WHEN o.base_currency_code=o.order_currency_code OR o.base_grand_total IS NULL THEN r.amount
                    ELSE r.amount*o.base_grand_total/nullif(o.grand_total,0) END,r.amount,r.confirmed_at,r.confirmed_at,
               r.refund,(r.refund OR r.n=1) AND NOT EXISTS (
                 SELECT 1 FROM gateway g WHERE g.order_id=r.order_id AND g.successful AND g.refund=r.refund
                    AND (NOT r.refund OR g.operator_id=r.facts->>'transaction_id')),
               r.facts->>'original_transaction_id',r.reference
        FROM reported r JOIN orders o ON o.id=r.order_id"#,
        r#"CREATE VIEW rr_order_balances AS
        SELECT o.id AS order_id,
          CASE WHEN o.origin='historical' THEN o.grand_total_invoiced ELSE t.paid END AS paid,t.paid_at,
          CASE WHEN o.origin='historical' THEN o.grand_total_refunded ELSE t.refunded END AS refunded
        FROM orders o LEFT JOIN LATERAL (
          SELECT sum(amount) FILTER (WHERE NOT refund) AS paid,
            max(confirmed_at) FILTER (WHERE NOT refund) AS paid_at,
            sum(amount) FILTER (WHERE refund) AS refunded
          FROM rr_payment_entries WHERE order_id=o.id AND counted
        ) t ON true"#,
    ] {
        tx.query(statement).statement().await?;
    }
    Ok(())
}
