use laravel::db::Transaction;

/// One purchase, reserved with the authority that owns the stock before anybody may pay for it. It is
/// not a sale hold: that stops a product from being sold at all.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for statement in [
        "CREATE TABLE purchase_reservations(
            id bigserial PRIMARY KEY, reference text NOT NULL UNIQUE, authority text NOT NULL,
            cart_id bigint REFERENCES cart(id) ON DELETE SET NULL,
            channel_id bigint NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
            order_id bigint UNIQUE REFERENCES orders(id) ON DELETE SET NULL,
            offer text NOT NULL, purchase jsonb NOT NULL,
            state text NOT NULL DEFAULT 'requested'
                CHECK(state IN ('requested','held','confirmed','released','expired','issued','refused')),
            remote_id text UNIQUE, version bigint CHECK(version>0), expires_at timestamptz NOT NULL,
            tries integer NOT NULL DEFAULT 0, unanswered integer NOT NULL DEFAULT 0, refusal text, review text, last_error text,
            abandoned_at timestamptz, payment_started_at timestamptz, closed_at timestamptz, due_at timestamptz,
            touched_at timestamptz NOT NULL, created_at timestamptz NOT NULL, updated_at timestamptz NOT NULL,
            CHECK(state IN ('requested','refused') OR (remote_id IS NOT NULL AND version IS NOT NULL))
        )",
        "CREATE UNIQUE INDEX purchase_reservations_open_cart ON purchase_reservations(cart_id) WHERE closed_at IS NULL",
        "CREATE INDEX purchase_reservations_due ON purchase_reservations(due_at) WHERE due_at IS NOT NULL",
        "CREATE TABLE purchase_reservation_lines(
            reservation_id bigint NOT NULL REFERENCES purchase_reservations(id) ON DELETE CASCADE,
            position integer NOT NULL, line text NOT NULL, product_id bigint NOT NULL, qty integer NOT NULL CHECK(qty>0),
            order_item_id bigint REFERENCES order_items(id) ON DELETE SET NULL,
            stock_item_id bigint UNIQUE REFERENCES order_items(id) ON DELETE SET NULL,
            PRIMARY KEY(reservation_id,position)
        )",
        "CREATE TABLE purchase_reservation_events(
            id bigserial PRIMARY KEY,
            reservation_id bigint NOT NULL REFERENCES purchase_reservations(id) ON DELETE CASCADE,
            reference text NOT NULL UNIQUE, event text NOT NULL CHECK(event IN ('confirm','reject','cancel','expire')),
            version bigint NOT NULL, order_reference text,
            state text NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','done','refused','superseded')),
            tries integer NOT NULL DEFAULT 0, error text,
            created_at timestamptz NOT NULL, settled_at timestamptz
        )",
        "CREATE UNIQUE INDEX purchase_reservation_events_pending ON purchase_reservation_events(reservation_id)
            WHERE state='pending'",
        // An integration sees these in the order, so they move its revision like any other change of it.
        "CREATE TRIGGER rr_api_purchase_reservations_revision AFTER UPDATE ON purchase_reservations FOR EACH ROW
            WHEN ((OLD.order_id,OLD.state,OLD.remote_id,OLD.version,OLD.expires_at,OLD.review)
                IS DISTINCT FROM (NEW.order_id,NEW.state,NEW.remote_id,NEW.version,NEW.expires_at,NEW.review))
            EXECUTE FUNCTION rr_capture_sales_revision()",
        // The writer's own transaction decides that the reservation has to be looked at again, so no
        // payment or cancellation can be committed without it.
        "CREATE FUNCTION rr_wake_purchase_reservation() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
           UPDATE purchase_reservations SET due_at='epoch'
             WHERE order_id=CASE WHEN TG_TABLE_NAME='orders' THEN (to_jsonb(NEW)->>'id')::bigint
                                 ELSE (to_jsonb(NEW)->>'order_id')::bigint END;
           RETURN NULL;
         END $$",
        "CREATE TRIGGER rr_wake_reservation AFTER INSERT OR UPDATE ON order_transactions
            FOR EACH ROW EXECUTE FUNCTION rr_wake_purchase_reservation()",
        "CREATE TRIGGER rr_wake_reservation AFTER INSERT ON order_events
            FOR EACH ROW WHEN (NEW.kind='external') EXECUTE FUNCTION rr_wake_purchase_reservation()",
        "CREATE TRIGGER rr_wake_reservation AFTER UPDATE OF status ON orders
            FOR EACH ROW WHEN (OLD.status IS DISTINCT FROM NEW.status) EXECUTE FUNCTION rr_wake_purchase_reservation()",
    ] {
        tx.query(statement).statement().await?;
    }
    Ok(())
}
