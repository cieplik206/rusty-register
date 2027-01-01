use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A hold changes what can be sold, without creating an inventory movement.
    tx.query(
        "CREATE FUNCTION rr_sale_hold_availability() RETURNS trigger LANGUAGE plpgsql AS $$
         DECLARE pid integer;
         BEGIN
           pid := CASE WHEN TG_OP='DELETE' THEN OLD.product_id ELSE NEW.product_id END;
           PERFORM rr_touch_resource('availability',pid,c.channel_id,'availability.changed')
             FROM products p JOIN product_channels c ON c.product_id=coalesce(p.parent_id,p.id)
             WHERE p.id=pid ORDER BY c.channel_id;
           RETURN NULL;
         END $$",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE TRIGGER rr_sale_hold_changed AFTER INSERT OR DELETE ON product_sale_holds
         FOR EACH ROW EXECUTE FUNCTION rr_sale_hold_availability()",
    )
    .statement()
    .await?;
    Ok(())
}
