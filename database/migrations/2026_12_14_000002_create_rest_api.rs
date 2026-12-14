use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        r#"CREATE TABLE rr_api_clients(
 name text PRIMARY KEY, channel_id bigint NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
 secret_hash text NOT NULL, scopes text NOT NULL, expires_at timestamptz NOT NULL
)"#,
    )
    .statement()
    .await?;
    tx.query(
        r#"CREATE TABLE rr_api_tokens(
 digest text PRIMARY KEY, subject text NOT NULL, channel_id bigint NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
 client text REFERENCES rr_api_clients(name) ON DELETE CASCADE, scopes text NOT NULL, expires_at timestamptz NOT NULL
)"#,
    )
    .statement()
    .await?;
    tx.query(r#"CREATE TABLE rr_api_carts(
 cart_id bigint PRIMARY KEY REFERENCES cart(id) ON DELETE CASCADE, owner_key text NOT NULL, revision bigint NOT NULL DEFAULT 1,
 locale text NOT NULL, quote_hash text, valid_until bigint, order_id bigint UNIQUE REFERENCES orders(id) ON DELETE SET NULL
)"#).statement().await?;
    tx.query(
        r#"CREATE TABLE rr_api_attempts(
 id bigserial PRIMARY KEY, order_id bigint UNIQUE NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
 owner_key text NOT NULL, state text NOT NULL, action_url text, created_at timestamptz NOT NULL DEFAULT now()
)"#,
    )
    .statement()
    .await?;
    tx.query(
        r#"CREATE TABLE rr_api_commands(
 actor text NOT NULL, channel_id bigint NOT NULL, key_hash text NOT NULL, fingerprint text NOT NULL, result jsonb,
 created_at timestamptz NOT NULL DEFAULT now(), PRIMARY KEY(actor,channel_id,key_hash)
)"#,
    )
    .statement()
    .await?;
    tx.query(
        r#"CREATE TABLE rr_api_documents(
 id bigserial PRIMARY KEY, actor text NOT NULL, channel_id bigint NOT NULL, reference text NOT NULL, kind text NOT NULL,
 resource_id bigint NOT NULL, fingerprint text NOT NULL, result jsonb NOT NULL,
 reason text, counted_at timestamptz, created_at timestamptz NOT NULL DEFAULT now(), UNIQUE(actor,channel_id,reference)
)"#,
    )
    .statement()
    .await?;
    tx.query(
        r#"CREATE TABLE rr_api_versions(
 kind text NOT NULL, resource_id bigint NOT NULL, channel_id bigint NOT NULL, revision bigint NOT NULL,
 changed_at timestamptz NOT NULL DEFAULT now(), PRIMARY KEY(kind,resource_id,channel_id)
)"#,
    )
    .statement()
    .await?;
    tx.query(r#"CREATE TABLE rr_api_changes(
 id bigserial PRIMARY KEY, channel_id bigint NOT NULL, kind text NOT NULL, resource_id bigint NOT NULL, revision bigint NOT NULL,
 event_type text NOT NULL, deleted boolean NOT NULL, occurred_at timestamptz NOT NULL DEFAULT now(), position bigint,
 attempts integer NOT NULL DEFAULT 0, delivered_at timestamptz, next_attempt_at timestamptz NOT NULL DEFAULT now()
)"#).statement().await?;
    tx.query(r#"CREATE UNIQUE INDEX rr_api_change_feed ON rr_api_changes(channel_id,position)"#)
        .statement()
        .await?;
    tx.query(r#"CREATE INDEX rr_api_unpublished ON rr_api_changes(channel_id,id) WHERE position IS NULL"#)
        .statement()
        .await?;
    tx.query(
        r#"CREATE TABLE rr_api_movements(
 id bigserial PRIMARY KEY, variant_id bigint NOT NULL, channel_id bigint, item_id bigint, previous_qty integer NOT NULL,
 new_qty integer NOT NULL, created_at timestamptz NOT NULL DEFAULT now(), actor text, reference text
)"#,
    )
    .statement()
    .await?;
    tx.query(r#"CREATE FUNCTION rr_touch_resource(k text, rid bigint, ch bigint, event text, removed boolean DEFAULT false) RETURNS void LANGUAGE plpgsql AS $$
DECLARE v bigint;
BEGIN
 IF ch IS NULL OR rid IS NULL THEN RETURN; END IF;
 INSERT INTO rr_api_versions(kind,resource_id,channel_id,revision) VALUES(k,rid,ch,2)
 ON CONFLICT(kind,resource_id,channel_id) DO UPDATE SET revision=rr_api_versions.revision+1,changed_at=clock_timestamp()
 RETURNING revision INTO v;
 INSERT INTO rr_api_changes(channel_id,kind,resource_id,revision,event_type,deleted)
 VALUES(ch,k,rid,v,event,removed);
END $$"#).statement().await?;
    tx.query(r#"CREATE FUNCTION rr_capture_sales_revision() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE oid bigint; ch bigint;
BEGIN
 -- Delivery of an invoice email does not change the business document.
 IF TG_OP='UPDATE' AND TG_TABLE_NAME IN ('invoices','shipments') AND
  (to_jsonb(NEW) - 'updated_at' - 'email_sent') = (to_jsonb(OLD) - 'updated_at' - 'email_sent') THEN RETURN NEW; END IF;
 IF TG_OP='UPDATE' AND to_jsonb(NEW) IS NOT DISTINCT FROM to_jsonb(OLD) THEN RETURN NEW; END IF;
 IF TG_TABLE_NAME='orders' THEN
  IF TG_OP='DELETE' OR (TG_OP='UPDATE' AND NEW.channel_id IS DISTINCT FROM OLD.channel_id) THEN
    PERFORM rr_touch_resource('order',OLD.id,OLD.channel_id,'order.deleted',true);
  END IF;
  IF TG_OP <> 'DELETE' THEN
    PERFORM rr_touch_resource('order',NEW.id,NEW.channel_id,CASE WHEN TG_OP='INSERT' THEN 'order.created' ELSE 'order.updated' END);
  END IF;
 ELSE
  oid := CASE WHEN TG_OP='DELETE' THEN OLD.order_id ELSE NEW.order_id END;
  IF TG_OP='UPDATE' AND OLD.order_id IS DISTINCT FROM NEW.order_id THEN
    SELECT channel_id INTO ch FROM orders WHERE id=OLD.order_id;
    PERFORM rr_touch_resource('order',OLD.order_id,ch,'order.updated');
  END IF;
  IF oid IS NOT NULL THEN
   SELECT channel_id INTO ch FROM orders WHERE id=oid;
   PERFORM rr_touch_resource('order',oid,ch,'order.updated');
  END IF;
 END IF;
 RETURN NULL;
END $$"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_orders_revision AFTER INSERT OR UPDATE OR DELETE ON orders FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_order_items_revision AFTER INSERT OR UPDATE OR DELETE ON order_items FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_order_payment_revision AFTER INSERT OR UPDATE OR DELETE ON order_payment FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_addresses_revision AFTER INSERT OR UPDATE OR DELETE ON addresses FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_invoices_revision AFTER INSERT OR UPDATE OR DELETE ON invoices FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_shipments_revision AFTER INSERT OR UPDATE OR DELETE ON shipments FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_refunds_revision AFTER INSERT OR UPDATE OR DELETE ON refunds FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_order_transactions_revision AFTER INSERT OR UPDATE OR DELETE ON order_transactions FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_rr_api_attempts_revision AFTER INSERT OR UPDATE OR DELETE ON rr_api_attempts FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()"#).statement().await?;
    tx.query(r#"CREATE FUNCTION rr_capture_stock_revision() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE ch bigint; prev integer; curr integer; pid bigint; iid bigint; source bigint;
BEGIN
 IF TG_OP='UPDATE' AND NEW IS NOT DISTINCT FROM OLD THEN RETURN NEW; END IF;
 prev := CASE WHEN TG_OP='INSERT' THEN 0 ELSE OLD.qty END;
 curr := CASE WHEN TG_OP='DELETE' THEN 0 ELSE NEW.qty END;
 pid := CASE WHEN TG_OP='DELETE' THEN OLD.product_id ELSE NEW.product_id END;
 IF TG_TABLE_NAME='product_inventories' THEN
  iid := CASE WHEN TG_OP='DELETE' THEN OLD.id ELSE NEW.id END;
  source := CASE WHEN TG_OP='DELETE' THEN OLD.inventory_source_id ELSE NEW.inventory_source_id END;
  IF TG_OP='UPDATE' AND (OLD.inventory_source_id,OLD.product_id) IS DISTINCT FROM (NEW.inventory_source_id,NEW.product_id) THEN
   FOR ch IN SELECT channel_id FROM channel_inventory_sources WHERE inventory_source_id=OLD.inventory_source_id ORDER BY channel_id LOOP
    PERFORM rr_touch_resource('source_item',iid,ch,'source_item.changed',OLD.inventory_source_id<>source);
    PERFORM rr_touch_resource('availability',OLD.product_id,ch,'availability.changed');
   END LOOP;
  END IF;
  FOR ch IN SELECT channel_id FROM channel_inventory_sources WHERE inventory_source_id=source ORDER BY channel_id LOOP
   PERFORM rr_touch_resource('source_item',iid,ch,'source_item.changed',TG_OP='DELETE');
   PERFORM rr_touch_resource('availability',pid,ch,'availability.changed');
  END LOOP;
  ch := NULL;
 ELSE
  ch := CASE WHEN TG_OP='DELETE' THEN OLD.channel_id ELSE NEW.channel_id END;
  PERFORM rr_touch_resource('availability',pid,ch,'availability.changed');
 END IF;
 IF prev IS DISTINCT FROM curr THEN
  INSERT INTO rr_api_movements(variant_id,channel_id,item_id,previous_qty,new_qty,actor,reference)
  VALUES(pid,ch,iid,prev,curr,nullif(current_setting('rr.api_actor',true),''),nullif(current_setting('rr.api_reference',true),''));
 END IF;
 RETURN NULL;
END $$"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_product_inventories_revision AFTER INSERT OR UPDATE OR DELETE ON product_inventories FOR EACH ROW EXECUTE FUNCTION rr_capture_stock_revision()"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_product_ordered_inventories_revision AFTER INSERT OR UPDATE OR DELETE ON product_ordered_inventories FOR EACH ROW EXECUTE FUNCTION rr_capture_stock_revision()"#).statement().await?;
    tx.query(r#"CREATE FUNCTION rr_api_sku_revision() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE r record;
BEGIN
 FOR r IN SELECT i.id,c.channel_id FROM product_inventories i JOIN channel_inventory_sources c USING(inventory_source_id)
 WHERE i.product_id=NEW.id ORDER BY i.id,c.channel_id LOOP
  PERFORM rr_touch_resource('source_item',r.id,r.channel_id,'source_item.changed');
 END LOOP;
 RETURN NEW;
END $$"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_product_sku AFTER UPDATE OF sku ON products FOR EACH ROW WHEN(NEW.sku IS DISTINCT FROM OLD.sku) EXECUTE FUNCTION rr_api_sku_revision()"#).statement().await?;
    tx.query(r#"CREATE TRIGGER rr_api_rma_revision AFTER INSERT OR UPDATE OR DELETE ON rma FOR EACH ROW EXECUTE FUNCTION rr_capture_sales_revision()"#).statement().await?;
    tx.query("CREATE INDEX rr_api_delivery_pending ON rr_api_changes(channel_id,id) WHERE delivered_at IS NULL AND attempts<10").statement().await?;
    tx.query("CREATE INDEX rr_api_expired_tokens ON rr_api_tokens(expires_at)")
        .statement()
        .await?;
    tx.query("CREATE INDEX rr_api_expired_commands ON rr_api_commands(created_at)")
        .statement()
        .await?;
    tx.query(r#"CREATE FUNCTION rr_capture_source_membership() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE r record;
BEGIN
 IF TG_OP='UPDATE' AND NEW IS NOT DISTINCT FROM OLD THEN RETURN NEW; END IF;
 IF TG_OP<>'INSERT' THEN
  FOR r IN SELECT id,product_id FROM product_inventories WHERE inventory_source_id=OLD.inventory_source_id ORDER BY id LOOP
   PERFORM rr_touch_resource('source_item',r.id,OLD.channel_id,'source_item.changed',true);
   PERFORM rr_touch_resource('availability',r.product_id,OLD.channel_id,'availability.changed');
  END LOOP;
 END IF;
 IF TG_OP<>'DELETE' THEN
  FOR r IN SELECT id,product_id FROM product_inventories WHERE inventory_source_id=NEW.inventory_source_id ORDER BY id LOOP
   PERFORM rr_touch_resource('source_item',r.id,NEW.channel_id,'source_item.changed');
   PERFORM rr_touch_resource('availability',r.product_id,NEW.channel_id,'availability.changed');
  END LOOP;
 END IF;
 RETURN NULL;
END $$"#).statement().await?;
    tx.query("CREATE TRIGGER rr_api_source_membership AFTER INSERT OR UPDATE OR DELETE ON channel_inventory_sources FOR EACH ROW EXECUTE FUNCTION rr_capture_source_membership()").statement().await?;
    tx.query(r#"CREATE FUNCTION rr_capture_source_status() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE r record;
BEGIN
 FOR r IN SELECT DISTINCT i.product_id,c.channel_id FROM product_inventories i JOIN channel_inventory_sources c USING(inventory_source_id)
 WHERE i.inventory_source_id=NEW.id ORDER BY i.product_id,c.channel_id LOOP
  PERFORM rr_touch_resource('availability',r.product_id,r.channel_id,'availability.changed');
 END LOOP;
 RETURN NULL;
END $$"#).statement().await?;
    tx.query("CREATE TRIGGER rr_api_source_status AFTER UPDATE OF status ON inventory_sources FOR EACH ROW WHEN(NEW.status IS DISTINCT FROM OLD.status) EXECUTE FUNCTION rr_capture_source_status()").statement().await?;
    Ok(())
}
