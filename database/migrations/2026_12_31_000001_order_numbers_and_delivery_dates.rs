use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for statement in [
        "ALTER TABLE orders ADD COLUMN expected_delivery_on date",
        "CREATE SEQUENCE rr_order_numbers",
        // Sequence values survive rollbacks, so concurrent checkouts never wait for each other or
        // reuse a number. The lock only covers moving the sequence to a configured first number.
        "CREATE FUNCTION rr_next_order_number(first bigint) RETURNS bigint LANGUAGE plpgsql AS $$
         DECLARE number bigint := nextval('rr_order_numbers');
         BEGIN
            IF number >= first THEN RETURN number; END IF;
            PERFORM pg_advisory_lock(hashtext('rr_order_numbers'));
            IF (SELECT last_value FROM rr_order_numbers) < first THEN
                PERFORM setval('rr_order_numbers', first, false);
            END IF;
            number := nextval('rr_order_numbers');
            PERFORM pg_advisory_unlock(hashtext('rr_order_numbers'));
            RETURN number;
         END $$",
        // Imported orders stay silent after the import too, whoever changes them.
        "CREATE OR REPLACE FUNCTION rr_capture_order_change() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
            IF current_setting('rusty_register.historical',true) IS DISTINCT FROM 'on' AND NEW.origin <> 'historical' THEN
                IF TG_OP = 'INSERT' THEN
                    INSERT INTO order_events(order_id,kind,source_key,payload,occurred_at) VALUES
                        (NEW.id,'created','created:' || NEW.id,jsonb_build_object('status',NEW.status,'channel_id',NEW.channel_id),CURRENT_TIMESTAMP);
                ELSE
                    INSERT INTO order_events(order_id,kind,payload,occurred_at) VALUES
                        (NEW.id,'status_changed',jsonb_build_object('previous',OLD.status,'status',NEW.status),CURRENT_TIMESTAMP);
                END IF;
            END IF;
            RETURN NEW;
         END $$",
        "CREATE OR REPLACE FUNCTION rr_capture_payment_posted() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
            IF current_setting('rusty_register.historical',true) IS DISTINCT FROM 'on'
                AND NOT EXISTS(SELECT 1 FROM orders WHERE id=NEW.order_id AND origin='historical')
                AND lower(coalesce(NEW.status,'')) IN ('paid','success','completed','captured','settled','payment_captured')
                AND lower(coalesce(NEW.type,'')) NOT IN ('refund','refunds','chargeback')
                AND NEW.amount > 0 AND NEW.transaction_id <> '' THEN
                INSERT INTO order_events(order_id,kind,source_key,payload,occurred_at) VALUES
                    (NEW.order_id,'payment_posted',jsonb_build_array('payment_posted',NEW.order_id,coalesce(NEW.payment_method,''),NEW.transaction_id)::text,
                    jsonb_build_object('transaction_id',NEW.transaction_id,'order_transaction_id',NEW.id,'method',NEW.payment_method,'amount',NEW.amount),CURRENT_TIMESTAMP)
                ON CONFLICT (source_key) DO NOTHING;
            END IF;
            RETURN NEW;
         END $$",
    ] {
        tx.query(statement).statement().await?;
    }
    Ok(())
}
