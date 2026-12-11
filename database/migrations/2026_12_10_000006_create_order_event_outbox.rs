use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_events", |t| {
            t.increments("id");
            t.integer("order_id").unsigned();
            t.string("kind");
            t.text("source_key").nullable();
            t.jsonb("payload");
            t.timestamp("occurred_at");
            t.timestamp("expanded_at").nullable();
            t.unique(["source_key"]);
            t.index(["expanded_at", "id"]);
            t.foreign(["order_id"]).references("orders", ["id"]).cascade_on_delete();
        })
        .await?;
    tx.schema()
        .create("order_event_deliveries", |t| {
            t.increments("id");
            t.integer("event_id").unsigned();
            t.string("receiver");
            t.timestamp("due_at");
            t.integer("attempts").unsigned().default("0");
            t.timestamp("delivered_at").nullable();
            t.string("lease").nullable();
            t.text("last_error").nullable();
            t.unique(["event_id", "receiver"]);
            t.index(["delivered_at", "due_at", "id"]);
            t.foreign(["event_id"])
                .references("order_events", ["id"])
                .cascade_on_delete();
        })
        .await?;
    // Plugins can persist a confirmed payment or status through their own ORM. Capture the change
    // in the writer's transaction, including rollbacks, regardless of which service wrote it.
    tx.query(r#"CREATE FUNCTION rr_capture_order_change() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF current_setting('rusty_register.historical',true) IS DISTINCT FROM 'on' THEN
                IF TG_OP = 'INSERT' THEN
                    INSERT INTO order_events(order_id,kind,source_key,payload,occurred_at) VALUES
                        (NEW.id,'created','created:' || NEW.id,jsonb_build_object('status',NEW.status,'channel_id',NEW.channel_id),CURRENT_TIMESTAMP);
                ELSE
                    INSERT INTO order_events(order_id,kind,payload,occurred_at) VALUES
                        (NEW.id,'status_changed',jsonb_build_object('previous',OLD.status,'status',NEW.status),CURRENT_TIMESTAMP);
                END IF;
            END IF;
            RETURN NEW;
        END $$"#).statement().await?;
    tx.query("CREATE TRIGGER rr_order_created AFTER INSERT ON orders FOR EACH ROW EXECUTE FUNCTION rr_capture_order_change()").statement().await?;
    tx.query("CREATE TRIGGER rr_order_status AFTER UPDATE OF status ON orders FOR EACH ROW WHEN (OLD.status IS DISTINCT FROM NEW.status) EXECUTE FUNCTION rr_capture_order_change()").statement().await?;
    tx.query(r#"CREATE FUNCTION rr_capture_payment_posted() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF current_setting('rusty_register.historical',true) IS DISTINCT FROM 'on'
                AND lower(coalesce(NEW.status,'')) IN ('paid','success','completed','captured','settled','payment_captured')
                AND lower(coalesce(NEW.type,'')) NOT IN ('refund','refunds','chargeback')
                AND NEW.amount > 0 AND NEW.transaction_id <> '' THEN
                INSERT INTO order_events(order_id,kind,source_key,payload,occurred_at) VALUES
                    (NEW.order_id,'payment_posted',jsonb_build_array('payment_posted',NEW.order_id,coalesce(NEW.payment_method,''),NEW.transaction_id)::text,
                    jsonb_build_object('transaction_id',NEW.transaction_id,'order_transaction_id',NEW.id,'method',NEW.payment_method,'amount',NEW.amount),CURRENT_TIMESTAMP)
                ON CONFLICT (source_key) DO NOTHING;
            END IF;
            RETURN NEW;
        END $$"#).statement().await?;
    tx.query("CREATE TRIGGER rr_order_transaction AFTER INSERT OR UPDATE OF status ON order_transactions FOR EACH ROW EXECUTE FUNCTION rr_capture_payment_posted()").statement().await?;
    Ok(())
}
