use super::orders::money;
use super::*;
use crate::checkout::{
    cart::{Cart, CartSession},
    decimal,
    quote::Quote,
};
use crate::models::{
    checkout::{Cart as Basket, CartItem},
    product::Product,
    sales::Order,
};
use crate::{
    payment,
    product::{data::product_channel_ids, type_instance::type_instance},
    shipping::registry,
    support::{core::config::is_truthy, translator},
};

mod checkout;

pub(super) async fn handle(ctx: &Context) -> Result<Reply> {
    match ctx.op {
        Op::ShowProduct => return product(ctx).await,
        Op::ShowAttempt => return checkout::attempt(ctx).await,
        _ => {}
    }
    let cart = Cart::new(CartSession::default(), None);
    let ch = ctx.channel;
    let owner = &ctx.actor;
    if ctx.op == Op::CreateCart {
        let locale = ctx.string("locale")?;
        let current = core::current();
        let channel = current.current_channel().ok_or_else(missing)?;
        if channel.resolve_locale_code(Some(locale)).await? != locale
            || ctx.string("currency")? != current.current_currency_code()
        {
            return Err(problem(422, "unsupported_cart_context"));
        }
        let basket = cart.create_inactive_cart(Some(ch)).await?;
        let id = basket.id;
        cart.activate_cart(id).await?;
        db::query!("INSERT INTO rr_api_carts(cart_id,owner_key,locale) VALUES({id},{owner},{locale})")
            .statement()
            .await?;
        return Ok(created(
            view(&basket, 1, locale, &[])?,
            format!("/api/v1/shop/carts/cart_{id}"),
        ));
    }
    let id = ctx.id("cart_id", "cart_")?;
    let row=db::query!("SELECT a.revision,a.locale,a.quote_hash,a.valid_until FROM rr_api_carts a JOIN cart c ON a.cart_id=c.id
 WHERE a.owner_key={owner} AND a.cart_id={id} AND c.channel_id={ch} AND c.customer_id IS NULL AND c.is_active AND a.order_id IS NULL
 FOR UPDATE OF a,c").select_one().await?.ok_or_else(missing)?;
    let mut revision = row.try_get::<i64>("revision")?;
    let locale = row.try_get::<String>("locale")?;
    if ctx.op.write() && ctx.number("expected_revision")? != revision {
        return Err(problem(409, "cart_revision_changed"));
    }
    translator::set_locale(locale.clone());
    let model = Basket::find_or_fail(id).await?;
    if model.cart_currency_code.as_deref() != Some(&core::current().current_currency_code()) {
        return Err(problem(409, "currency_changed"));
    }
    cart.set_cart(model.clone()).await?;
    if !matches!(
        ctx.op,
        Op::ShowCart | Op::AddCartItem | Op::EditCartItem | Op::SetCoupon
    ) && cart.requires_sign_in_to_checkout(false).await?
    {
        return Err(problem(403, "sign_in_required"));
    }
    let mut emptied = false;
    if !matches!(ctx.op, Op::ShowCart | Op::AddCartItem) && !model.items().exists().await? {
        return Err(problem(409, "empty_cart"));
    }
    match ctx.op {
        Op::EditCartItem => {
            let item_id = ctx.id("item_id", "cartline_")?;
            let quantity = ctx.number("quantity")?;
            if !model.items().filter(CartItem::id.eq(item_id)).exists().await? {
                return Err(missing());
            }
            if quantity == 0 {
                if !cart.remove_item(item_id).await? {
                    return Err(missing());
                }
                emptied = !model.items().exists().await?;
                if emptied {
                    cart.remove_coupon_code().await?;
                }
            } else {
                let mut data = json!({"qty":{}});
                data["qty"][item_id.to_string()] = json!(quantity);
                cart.update_items(data)
                    .await
                    .map_err(|_| problem(409, "quantity_unavailable"))?;
                if i64::from(CartItem::find_or_fail(item_id).await?.quantity) != quantity {
                    return Err(problem(409, "quantity_unavailable"));
                }
            }
        }
        Op::SetCoupon => {
            use crate::models::cart_rule::{CartRule, CartRuleCoupon};
            let code = ctx.body["coupon"].as_str();
            if let Some(code) = code {
                let coupon = CartRuleCoupon::query()
                    .filter(CartRuleCoupon::code.eq(code))
                    .first()
                    .await?
                    .ok_or_else(|| problem(422, "invalid_coupon"))?;
                if !CartRule::find(coupon.cart_rule_id)
                    .await?
                    .is_some_and(|rule| rule.status)
                {
                    return Err(problem(422, "invalid_coupon"));
                }
            }
            cart.set_coupon_code(code).await?;
        }
        Op::ShowCart => {}
        Op::AddCartItem => add(ctx, &cart).await?,
        Op::SetAddresses => {
            let mut billing = address(&ctx.body["billing"], &ctx.body["email"])?;
            billing["use_for_shipping"] = json!(ctx.body.get("shipping").is_none());
            let mut input = json!({"billing":billing});
            for field in ["invoice_requested", "buyer_note"] {
                if let Some(value) = ctx.body.get(field) {
                    input[field] = value.clone();
                }
            }
            if let Some(shipping) = ctx.body.get("shipping") {
                input["shipping"] = address(shipping, &ctx.body["email"])?;
            }
            use crate::http::handlers::shop::api::onepage::{cart_address_rules, validate_owned};
            validate_owned(&input, &cart_address_rules(&input, &cart).await?).await?;
            cart.save_addresses(input).await?;
            // Guest contact is independent of the invoice recipient.
            if model.customer_id.is_none() {
                let email = ctx.string("email")?;
                let buyer = &ctx.body["buyer"];
                let first = buyer["first_name"].as_str();
                let last = buyer["last_name"].as_str();
                let phone = json!({"buyer_phone":buyer["phone"]});
                let address_id = model.billing_address().first_or_fail().await?.id;
                db::query!("UPDATE addresses SET additional=coalesce(additional,jsonb_build_object()) || {phone}::jsonb WHERE id={address_id}").statement().await?;
                db::query!(
                    "UPDATE cart SET customer_email={email},customer_first_name=coalesce({first},customer_first_name),
                    customer_last_name=coalesce({last},customer_last_name) WHERE id={id} AND customer_id IS NULL"
                )
                .statement()
                .await?;
                cart.set_cart(Basket::find_or_fail(id).await?).await?;
            }
        }
        Op::ListDeliveryOptions => {
            let quote = cart.quote().await?.ok_or_else(missing)?;
            let code = core::current().current_currency_code();
            let mut items = Vec::new();
            for offer in quote.offers {
                let method = offer.rate.method;
                let pickup = registry::selection(Some(&method), &Value::Null).is_some();
                items.push(json!({"offer_id":method,"method":method,"price":money(Some(&offer.charge),&code)?,"pickup_required":pickup,"expires_at":timestamp(now()+600)?}));
            }
            return Ok(ok(json!({"revision":revision,"items":items})));
        }
        Op::SelectDelivery => {
            let method = ctx.string("offer_id")?;
            let address = model
                .shipping_address()
                .first()
                .await?
                .ok_or_else(|| problem(409, "shipping_address_required"))?;
            if !cart.save_shipping_method(method).await? {
                return Err(problem(409, "shipping_unavailable"));
            }
            let mut additional = address.additional.unwrap_or_else(|| json!({}));
            if let Some((_, choice)) = registry::selection(Some(method), &additional) {
                additional[choice.key] = ctx.point.clone().ok_or_else(|| problem(422, "invalid_pickup"))?;
            } else if ctx.point.is_some() {
                return Err(invalid());
            }
            let address_id = address.id;
            db::query!("UPDATE addresses SET additional={additional} WHERE id={address_id} AND cart_id={id}")
                .statement()
                .await?;
        }
        Op::ListPaymentOptions | Op::SelectPayment => {
            let quote = cart.quote().await?.ok_or_else(missing)?;
            if model.billing_address().first().await?.is_none()
                || (quote.delivery != crate::checkout::quote::Delivery::NotRequired && quote.selected().is_none())
            {
                return Err(problem(409, "incomplete_delivery"));
            }
            if ctx.op == Op::ListPaymentOptions {
                let mut methods = Vec::new();
                for gateway in payment::gateways::all() {
                    if gateway.is_available(&cart).await? {
                        methods.push(json!({"method":gateway.code(),"label":gateway.listing().await?.title,"kind":if payment::is_offline(gateway.code()){"offline"}else{"online"}}));
                    }
                }
                return Ok(ok(json!({"revision":revision,"items":methods})));
            }
            let method = ctx.string("method")?;
            if !payment::is_available(&cart, method).await?
                || cart.save_payment_method(&json!({"method":method})).await?.is_none()
            {
                return Err(problem(409, "payment_unavailable"));
            }
        }
        Op::ShowQuote | Op::PlaceOrder => {
            return Box::pin(checkout::confirm(
                ctx,
                &cart,
                revision,
                &locale,
                row.try_get("quote_hash")?,
                row.try_get("valid_until")?,
            ))
            .await;
        }
        _ => return Err(missing()),
    }
    if ctx.op.write() {
        if !emptied {
            cart.collect_totals().await?;
        }
        if ctx.op == Op::SetCoupon
            && Basket::find_or_fail(id).await?.coupon_code.as_deref() != ctx.body["coupon"].as_str()
        {
            return Err(problem(422, "invalid_coupon"));
        }
        revision += 1;
        db::query!("UPDATE rr_api_carts SET revision={revision},quote_hash=NULL,valid_until=NULL WHERE cart_id={id}")
            .statement()
            .await?;
    }
    let current = Basket::find_or_fail(id).await?;
    let items = current.items().order_by(CartItem::id).get().await?;
    Ok(ok(view(&current, revision, &locale, &items)?))
}

fn view(model: &Basket, revision: i64, locale: &str, items: &[CartItem]) -> Result<Value> {
    let currency = model.cart_currency_code.as_deref().ok_or_else(invalid)?;
    let mut lines = Vec::new();
    for item in items {
        let variant = item
            .additional
            .as_ref()
            .and_then(|v| v.get("selected_configurable_option"))
            .and_then(Value::as_u64)
            .unwrap_or(u64::from(item.product_id));
        lines.push(json!({"id":format!("cartline_{}",item.id),"variant_id":format!("var_{variant}"),"sku":item.sku,"qty":item.quantity,"line_gross":money(Some(&item.total_incl_tax),currency)?}));
    }
    Ok(
        json!({"id":format!("cart_{}",model.id),"revision":revision,"channel":core::current().current_channel_code(),"currency":currency,"locale":locale,"coupon":model.coupon_code,"lines":lines}),
    )
}

fn address(input: &Value, email: &Value) -> Result<Value> {
    let name = input["name"].as_str().ok_or_else(invalid)?.trim();
    let (first, last) = name.split_once(' ').ok_or_else(invalid)?;
    let mut lines = vec![&input["street"]];
    for key in ["house_number", "apartment_number"] {
        if let Some(value) = input.get(key) {
            lines.push(value);
        }
    }
    Ok(
        json!({"first_name":first,"last_name":last.trim(),"address":lines,"company_name":input["company_name"],"vat_id":input["vat_id"],"city":input["city"],"postcode":input["postal_code"],"country":input["country"],
 "phone":input["phone"],"state":input["state"],"email":input.get("email").unwrap_or(email)}),
    )
}

async fn visible(ch: u32, pid: u32) -> Result<Product> {
    let p = Product::find(pid).await?.ok_or_else(missing)?;
    if !product_channel_ids(p.parent_id.unwrap_or(pid)).await?.contains(&ch)
        || !is_truthy(&p.attribute_value("status").await?)
    {
        return Err(missing());
    }
    Ok(p)
}

async fn product(ctx: &Context) -> Result<Reply> {
    let id = ctx.id("product_id", "prod_")?;
    if ctx
        .q("currency")
        .is_some_and(|s| s != core::current().current_currency_code())
        || ctx
            .q("locale")
            .is_some_and(|s| s != crate::support::translator::locale())
    {
        return Err(problem(422, "unsupported_product_context"));
    }
    let parent = visible(ctx.channel, id).await?;
    if parent.parent_id.is_some() || !is_truthy(&parent.attribute_value("visible_individually").await?) {
        return Err(missing());
    }
    let name = parent.attribute_value("name").await?;
    let currency = core::current().current_currency_code();
    let mut items = Vec::new();
    let mut rev = 1;
    let variants = if parent.r#type == "configurable" {
        parent.variants().order_by(Product::id).get().await?
    } else {
        vec![parent.clone()]
    };
    let attrs = if parent.r#type == "configurable" {
        crate::product::configurable::super_attributes_of(&parent).await?
    } else {
        vec![]
    };
    for variant in variants {
        if !is_truthy(&variant.attribute_value("status").await?) {
            continue;
        }
        let mut options = Vec::new();
        for a in &attrs {
            let val = variant.attribute_value(&a.code).await?;
            options.push(json!({"attribute":a.code,"option":core::config::display(&val)}));
        }
        let instance = type_instance(&variant);
        let price = decimal(
            core::current()
                .convert_price(instance.final_price(None).await?, None)
                .await?,
        );
        let stock = inventory::availability(ctx, variant.id).await?;
        rev = rev.max(stock["revision"].as_i64().unwrap_or(1));
        let availability = if stock["managed"] == false && stock["salable"].is_null() {
            "unlimited"
        } else if stock["salable"] == 0 {
            if stock["backorders"] == true {
                "backorder"
            } else {
                "out_of_stock"
            }
        } else {
            "in_stock"
        };
        items.push(json!({"id":format!("var_{}",variant.id),"sku":variant.sku,"options":options,"price":money(Some(&price),&currency)?,"availability":availability}));
    }
    Ok(ok(
        json!({"id":format!("prod_{id}"),"name":name,"revision":rev,"variants":items}),
    ))
}

async fn add(ctx: &Context, cart: &Cart) -> Result<()> {
    let variant = visible(ctx.channel, parse_id(ctx.string("variant_id")?, "var_")?).await?;
    let mut data = json!({"quantity":ctx.body["qty"]});
    let product = if let Some(parent) = variant.parent_id {
        let model = visible(ctx.channel, parent).await?;
        if model.r#type != "configurable" {
            return Err(invalid());
        }
        data["selected_configurable_option"] = json!(variant.id);
        model
    } else {
        variant
    };
    if !is_truthy(&product.attribute_value("visible_individually").await?) {
        return Err(missing());
    }
    data["product_id"] = json!(product.id);
    if product.r#type == "bundle" {
        let pid = product.id;
        let mut opts = json!({});
        let mut quantities = json!({});
        for entry in ctx.body["components"].as_array().ok_or_else(invalid)? {
            let option = parse_id(entry["option_id"].as_str().ok_or_else(invalid)?, "opt_")?;
            let child = parse_id(entry["variant_id"].as_str().ok_or_else(invalid)?, "var_")?;
            let selection=db::query!("SELECT p.id FROM product_bundle_option_products p JOIN product_bundle_options o ON o.id=p.product_bundle_option_id
 WHERE o.id={option} AND o.product_id={pid} AND p.product_id={child}").scalar::<u32>().await?.ok_or_else(invalid)?;
            let key = option.to_string();
            if !opts[&key].is_array() {
                opts[&key] = json!([]);
            }
            opts[&key].as_array_mut().ok_or_else(invalid)?.push(json!(selection));
            quantities[&key] = entry["qty"].clone();
        }
        data["bundle_options"] = opts;
        data["bundle_option_qty"] = quantities;
    } else if ctx.body.get("components").is_some() {
        return Err(invalid());
    }
    cart.add_product(&product, data).await?;
    Ok(())
}

pub(super) async fn verify_pickup(ctx: &Context) -> Result<Option<Value>> {
    let id = ctx.id("cart_id", "cart_")?;
    let actor = &ctx.actor;
    let ch = ctx.channel;
    let row=db::query!("SELECT c.shipping_method,a.additional FROM cart c JOIN rr_api_carts x ON x.cart_id=c.id LEFT JOIN addresses a ON a.cart_id=c.id AND a.address_type='cart_shipping'
 WHERE c.id={id} AND x.owner_key={actor} AND c.channel_id={ch} AND x.order_id IS NULL").select_one().await?;
    let Some(row) = row else { return Ok(None) };
    let method = row.try_get::<Option<String>>("shipping_method")?;
    let additional = row.try_get::<Option<Value>>("additional")?.unwrap_or(Value::Null);
    let selecting = ctx.op == Op::SelectDelivery;
    let chosen = if selecting {
        Some(ctx.string("offer_id")?)
    } else {
        method.as_deref()
    };
    if let Some((carrier, spec)) = registry::selection(chosen, &additional) {
        let key = if selecting {
            ctx.body["pickup_point_id"].as_str()
        } else {
            spec.id.as_deref()
        }
        .ok_or_else(invalid)?;
        return carrier
            .verify_selection(key)
            .await?
            .map(Some)
            .ok_or_else(|| problem(422, "invalid_pickup"));
    }
    if ctx.body.get("pickup_point_id").is_some() {
        return Err(invalid());
    }
    Ok(None)
}

pub(super) async fn start_attempt(ctx: &Context, reply: &Value) -> Result<()> {
    checkout::start(ctx, reply).await
}
