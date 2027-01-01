use laravel::db::Transaction;

/// Publishing a card writes dozens of rows. One transaction now leaves one change of each product in
/// the feed, and the category, image and variant links count as changes of the card too.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        // The checksum of the original file. Images stored earlier have none until an upload compares them.
        "ALTER TABLE product_images ADD COLUMN sha256 char(64)",
        "ALTER TABLE rr_api_changes ADD COLUMN tx xid8",
        "CREATE INDEX rr_api_change_of_tx ON rr_api_changes(tx,resource_id) WHERE position IS NULL",
        r#"CREATE OR REPLACE FUNCTION rr_touch_resource(k text, rid bigint, ch bigint, event text, removed boolean DEFAULT false) RETURNS void LANGUAGE plpgsql AS $$
        DECLARE v bigint;
        BEGIN
          IF ch IS NULL OR rid IS NULL THEN RETURN; END IF;
          INSERT INTO rr_api_versions(kind,resource_id,channel_id,revision) VALUES(k,rid,ch,2)
          ON CONFLICT(kind,resource_id,channel_id) DO UPDATE SET revision=rr_api_versions.revision+1,changed_at=clock_timestamp()
          RETURNING revision INTO v;
          IF k='product' THEN
            UPDATE rr_api_changes SET revision=v,event_type=event,deleted=removed
              WHERE tx=pg_current_xact_id() AND resource_id=rid AND channel_id=ch AND kind=k AND position IS NULL;
            IF FOUND THEN RETURN; END IF;
          END IF;
          INSERT INTO rr_api_changes(channel_id,kind,resource_id,revision,event_type,deleted,tx)
          VALUES(ch,k,rid,v,event,removed,pg_current_xact_id());
        END $$"#,
        r#"CREATE FUNCTION rr_variant_membership() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
          IF TG_OP<>'INSERT' AND OLD.parent_id IS NOT NULL THEN PERFORM rr_touch_product(OLD.parent_id); END IF;
          IF TG_OP<>'DELETE' AND NEW.parent_id IS NOT NULL THEN PERFORM rr_touch_product(NEW.parent_id); END IF;
          RETURN NULL;
        END $$"#,
        "CREATE TRIGGER rr_variant_created AFTER INSERT OR DELETE ON products FOR EACH ROW EXECUTE FUNCTION rr_variant_membership()",
        "CREATE TRIGGER rr_variant_moved AFTER UPDATE OF parent_id ON products FOR EACH ROW
            WHEN(NEW.parent_id IS DISTINCT FROM OLD.parent_id) EXECUTE FUNCTION rr_variant_membership()",
        r#"CREATE FUNCTION rr_image_text() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
          IF TG_OP='UPDATE' AND NEW IS NOT DISTINCT FROM OLD THEN RETURN NULL; END IF;
          PERFORM rr_touch_product(product_id) FROM product_images
            WHERE id=CASE WHEN TG_OP='DELETE' THEN OLD.product_image_id ELSE NEW.product_image_id END;
          RETURN NULL;
        END $$"#,
        "CREATE TRIGGER rr_catalog_image_texts AFTER INSERT OR UPDATE OR DELETE ON product_image_translations FOR EACH ROW EXECUTE FUNCTION rr_image_text()",
        "CREATE TRIGGER rr_catalog_images AFTER INSERT OR DELETE OR UPDATE OF path,product_id,position ON product_images FOR EACH ROW EXECUTE FUNCTION rr_catalog_revision()",
        "CREATE TRIGGER rr_catalog_categories AFTER INSERT OR UPDATE OR DELETE ON product_categories FOR EACH ROW EXECUTE FUNCTION rr_catalog_revision()",
        "CREATE TRIGGER rr_catalog_super_attributes AFTER INSERT OR UPDATE OR DELETE ON product_super_attributes FOR EACH ROW EXECUTE FUNCTION rr_catalog_revision()",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
