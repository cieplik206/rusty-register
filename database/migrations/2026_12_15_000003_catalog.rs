use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        r#"CREATE FUNCTION rr_touch_product(pid bigint) RETURNS void LANGUAGE plpgsql AS $$
        DECLARE ch bigint;
        BEGIN
          FOR ch IN SELECT c.channel_id FROM products p JOIN product_channels c ON c.product_id=coalesce(p.parent_id,p.id)
            WHERE p.id=pid ORDER BY c.channel_id LOOP
            PERFORM rr_touch_resource('product',pid,ch,'product.changed');
          END LOOP;
        END $$"#,
        r#"CREATE FUNCTION rr_catalog_revision() RETURNS trigger LANGUAGE plpgsql AS $$
        DECLARE pid bigint;
        BEGIN
          IF TG_OP='UPDATE' AND NEW IS NOT DISTINCT FROM OLD THEN RETURN NEW; END IF;
          IF TG_TABLE_NAME='products' THEN
            IF TG_OP<>'INSERT' THEN
              IF TG_OP='DELETE' OR OLD.parent_id IS DISTINCT FROM NEW.parent_id THEN
                PERFORM rr_touch_resource('product',OLD.id,channel_id,'product.deleted',true) FROM product_channels WHERE product_id=coalesce(OLD.parent_id,OLD.id);
              END IF;
            END IF;
            IF TG_OP<>'DELETE' THEN PERFORM rr_touch_product(NEW.id); END IF;
          ELSIF TG_TABLE_NAME='product_channels' THEN
            IF TG_OP<>'INSERT' THEN
              FOR pid IN SELECT OLD.product_id UNION SELECT id FROM products WHERE parent_id=OLD.product_id LOOP
                PERFORM rr_touch_resource('product',pid,OLD.channel_id,'product.deleted',true);
              END LOOP;
            END IF;
            IF TG_OP<>'DELETE' THEN
              FOR pid IN SELECT NEW.product_id UNION SELECT id FROM products WHERE parent_id=NEW.product_id LOOP
                PERFORM rr_touch_product(pid);
              END LOOP;
            END IF;
          ELSE
            IF TG_OP='DELETE' OR (TG_OP='UPDATE' AND NEW.product_id<>OLD.product_id) THEN PERFORM rr_touch_product(OLD.product_id); END IF;
            IF TG_OP<>'DELETE' THEN PERFORM rr_touch_product(NEW.product_id); END IF;
          END IF;
          RETURN NULL;
        END $$"#,
        "CREATE TRIGGER rr_catalog_product AFTER INSERT OR UPDATE OR DELETE ON products FOR EACH ROW EXECUTE FUNCTION rr_catalog_revision()",
        "CREATE TRIGGER rr_catalog_membership AFTER INSERT OR UPDATE OR DELETE ON product_channels FOR EACH ROW EXECUTE FUNCTION rr_catalog_revision()",
        "CREATE TRIGGER rr_catalog_attributes AFTER INSERT OR UPDATE OR DELETE ON product_attribute_values FOR EACH ROW EXECUTE FUNCTION rr_catalog_revision()",
        "CREATE TRIGGER rr_catalog_prices AFTER INSERT OR UPDATE OR DELETE ON product_price_indices FOR EACH ROW EXECUTE FUNCTION rr_catalog_revision()",
        "CREATE TRIGGER rr_catalog_groups AFTER INSERT OR UPDATE OR DELETE ON product_customer_group_prices FOR EACH ROW EXECUTE FUNCTION rr_catalog_revision()",
        "CREATE INDEX rr_attribute_lookup ON product_attribute_values(attribute_id,text_value,product_id) WHERE length(text_value)<128",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
