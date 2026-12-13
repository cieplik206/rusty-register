//! Port of `packages/Webkul/CartRule/src/Helpers/CartRule.php`.

use std::collections::HashMap;

use laravel::db::{self, Builder, col};
use laravel::event::{Event, listener};
use laravel::model::update;

use crate::checkout::events::CartTotalsCollecting;
use crate::checkout::{decimal, float};
use crate::models::cart_rule::{CartRule, CartRuleCoupon, CartRuleCouponUsage, CartRuleCustomer};
use crate::models::checkout::{Cart, CartItem, CartShippingRate};
use crate::models::product::Product;
use crate::product::types;
use crate::rule::validator::{RuleEntity, Validator};
use crate::support::{core, php};

/// The hidden context key the signed-in customer's group id is kept under, for
/// [`cart_rule_query`].
pub const CUSTOMER_GROUP_CONTEXT_KEY: &str = "customer.group_id";

/// Port of `Webkul\CartRule\Listeners\Cart::applyCartRules` (`checkout.cart.collect.totals.before`):
/// apply the cart rules before the cart is totalled.
#[listener(at_dispatch)]
pub async fn apply_cart_rules(event: Event<CartTotalsCollecting>) -> laravel::Result<()> {
    collect(&event.cart).await
}

/// Port of `Webkul\CartRule\Helpers\CartRule::getCartRuleQuery`: the active cart rules of the
/// current channel and customer group whose `starts_from`/`ends_till` window holds the current
/// moment, by sort order.
pub fn cart_rule_query() -> Builder<CartRule> {
    let customer_group_id = laravel::context::get_hidden::<u32>(CUSTOMER_GROUP_CONTEXT_KEY);
    let channel_id = core::try_current().and_then(|core| core.current_channel().map(|channel| channel.id));

    cart_rule_query_for(customer_group_id, channel_id)
}

/// `getCartRuleQuery()` for the customer group (the guest group when `None`) and the channel (the
/// configured default channel when `None`).
fn cart_rule_query_for(customer_group_id: Option<u32>, channel_id: Option<u32>) -> Builder<CartRule> {
    let now = laravel::now();

    let customer_groups = match customer_group_id {
        Some(customer_group_id) => db::table("cart_rule_customer_groups")
            .select(["cart_rule_id"])
            .filter(col("customer_group_id").eq(customer_group_id)),
        None => db::table("cart_rule_customer_groups").select(["cart_rule_id"]).filter(
            col("customer_group_id").is_in(
                db::table("customer_groups")
                    .select(["id"])
                    .filter(col("code").eq("guest")),
            ),
        ),
    };

    let channels = match channel_id {
        Some(channel_id) => db::table("cart_rule_channels")
            .select(["cart_rule_id"])
            .filter(col("channel_id").eq(channel_id)),
        None => db::table("cart_rule_channels").select(["cart_rule_id"]).filter(
            col("channel_id").is_in(
                db::table("channels")
                    .select(["id"])
                    .filter(col("code").eq(core::config::app_channel())),
            ),
        ),
    };

    CartRule::query()
        .filter(CartRule::id.is_in(customer_groups))
        .filter(CartRule::id.is_in(channels))
        .filter(CartRule::starts_from.le(now.clone()) | CartRule::starts_from.is_null())
        .filter(CartRule::ends_till.ge(now) | CartRule::ends_till.is_null())
        .filter(CartRule::status.eq(true))
        .order_by(CartRule::sort_order)
}

/// Apply merchandise rules before carriers quote. Shipping rules run on each fresh offer.
pub async fn collect(cart: &Cart) -> laravel::Result<()> {
    rules(cart).await?.collect().await
}

pub(crate) async fn rules(cart: &Cart) -> laravel::Result<CartRuleHelper> {
    let core = core::load().await?;
    let customer_group_id = crate::customer::current_group().await?.id;
    let channel_id = core.current_channel().map(|channel| channel.id);

    let cart_rules = cart_rule_query_for(Some(customer_group_id), channel_id).get().await?;

    Ok(CartRuleHelper {
        cart: cart.clone(),
        cart_rules,
        can_process_rule_cache: HashMap::new(),
        item_totals: HashMap::new(),
        validator: Validator,
    })
}

/// `$this->itemTotals[$rule->id]`: the base price of the items a `cart_fixed` rule discounts, and
/// how many they are.
struct ItemTotals {
    base_total_price: f64,
    total_items: usize,
}

/// The state `Webkul\CartRule\Helpers\CartRule` keeps while collecting one cart.
pub(crate) struct CartRuleHelper {
    cart: Cart,
    cart_rules: Vec<CartRule>,
    can_process_rule_cache: HashMap<u32, bool>,
    item_totals: HashMap<u32, ItemTotals>,
    validator: Validator,
}

impl CartRuleHelper {
    /// Port of `CartRule::collect`.
    async fn collect(&mut self) -> laravel::Result<()> {
        if self.cart_rules.is_empty()
            && self
                .cart
                .base_discount_amount
                .as_ref()
                .is_none_or(|amount| float(amount) == 0.0)
        {
            return Ok(());
        }

        let mut applied_cart_rule_ids: Vec<u32> = Vec::new();

        let items = self.cart.items().order_by(CartItem::id).get().await?;

        self.calculate_cart_item_totals(&items).await?;

        for item in items {
            let (item, item_cart_rule_ids) = self.process(item).await?;
            update!(CartItem::query().filter(CartItem::id.eq(item.id)) {
                discount_percent:item.discount_percent.clone(),
                discount_amount:item.discount_amount.clone(),
                base_discount_amount:item.base_discount_amount.clone(),
                coupon_code:item.coupon_code.clone(),
                applied_cart_rule_ids:item.applied_cart_rule_ids.clone(),
            })
            .await?;

            applied_cart_rule_ids.extend(item_cart_rule_ids);

            let has_children = CartItem::query()
                .filter(CartItem::parent_id.eq(item.id))
                .first()
                .await?
                .is_some();

            if has_children
                && let Some(product) = Product::find(item.product_id).await?
                && types::is_children_calculated(&product.r#type)
            {
                divide_discount(&item).await?;
            }
        }

        let mut unique: Vec<u32> = Vec::new();
        for id in applied_cart_rule_ids {
            if !unique.contains(&id) {
                unique.push(id);
            }
        }

        let applied = unique.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        update!(self.cart { applied_cart_rule_ids: applied }).await?;

        if !self.check_coupon_code().await? {
            update!(self.cart { coupon_code: None::<String> }).await?;
        }

        Ok(())
    }

    /// Port of `CartRule::calculateCartItemTotals`: what each `cart_fixed` rule spreads its discount
    /// over.
    async fn calculate_cart_item_totals(&mut self, items: &[CartItem]) -> laravel::Result<()> {
        for index in 0..self.cart_rules.len() {
            let rule = self.cart_rules[index].clone();

            if rule.action_type.as_deref() != Some("cart_fixed") {
                continue;
            }

            if !self.can_process_rule(&rule).await? {
                continue;
            }

            let mut total_base_price = 0.0;
            let mut valid_count = 0;

            for item in items {
                if !self.validator.validate(&rule, RuleEntity::CartItem(item)).await? {
                    continue;
                }

                total_base_price += float(&item.base_price) * discounted_quantity(&rule, item);

                valid_count += 1;
            }

            self.item_totals.insert(
                rule.id,
                ItemTotals {
                    base_total_price: total_base_price,
                    total_items: valid_count,
                },
            );
        }

        Ok(())
    }

    /// Port of `CartRule::process`: discount the item by each rule that applies to it, answering
    /// the ids of the rules applied.
    async fn process(&mut self, mut item: CartItem) -> laravel::Result<(CartItem, Vec<u32>)> {
        let core = core::load().await?;

        item.discount_percent = decimal(0.0);
        item.discount_amount = decimal(0.0);
        item.base_discount_amount = decimal(0.0);

        let mut item_discount_percent = 0.0;
        let mut item_discount_amount = 0.0;
        let mut item_base_discount_amount = 0.0;
        let mut coupon_code = item.coupon_code.clone();

        let mut applied_rule_ids: Vec<u32> = Vec::new();

        let price = float(&item.price);
        let base_price = float(&item.base_price);

        for index in 0..self.cart_rules.len() {
            let rule = self.cart_rules[index].clone();

            if !self.can_process_rule(&rule).await? {
                continue;
            }

            if !self.validator.validate(&rule, RuleEntity::CartItem(&item)).await? {
                continue;
            }

            if let Some(code) = primary_coupon_code(&rule).await?.filter(|code| !code.is_empty()) {
                coupon_code = Some(code);
            }

            let quantity = discounted_quantity(&rule, &item);
            let rule_discount_amount = float(&rule.discount_amount);

            let mut discount_amount = 0.0;
            let mut base_discount_amount = 0.0;

            match rule.action_type.as_deref().unwrap_or_default() {
                "by_percent" => {
                    let rule_percent = rule_discount_amount.min(100.0);

                    discount_amount = (quantity * price - item_discount_amount) * (rule_percent / 100.0);

                    base_discount_amount = (quantity * base_price - item_base_discount_amount) * (rule_percent / 100.0);

                    if rule.discount_quantity == 0 || f64::from(rule.discount_quantity) > quantity {
                        item_discount_percent = (item_discount_percent + rule_percent).min(100.0);
                    }
                }
                "by_fixed" => {
                    discount_amount = quantity * core.convert_price(rule_discount_amount, None).await?;

                    base_discount_amount = quantity * rule_discount_amount;
                }
                "cart_fixed" => {
                    let (total_items, base_total_price) = self
                        .item_totals
                        .get(&rule.id)
                        .map_or((0, 0.0), |totals| (totals.total_items, totals.base_total_price));

                    if total_items <= 1 {
                        discount_amount = core.convert_price(rule_discount_amount, None).await?;

                        base_discount_amount = (base_price * quantity).min(rule_discount_amount);
                    } else {
                        let discount_rate = base_price * quantity / base_total_price;

                        let max_discount = rule_discount_amount * discount_rate;

                        discount_amount = core.convert_price(max_discount, None).await?;

                        base_discount_amount = (base_price * quantity).min(max_discount);
                    }
                }
                "buy_x_get_y" => {
                    let discount_step =
                        crate::product::data::to_number(&serde_json::Value::String(rule.discount_step.clone()))
                            .unwrap_or(0.0);

                    if discount_step != 0.0 && rule_discount_amount <= discount_step {
                        let buy_and_discount_qty = discount_step + rule_discount_amount;

                        let qty_period = (quantity / buy_and_discount_qty).floor();

                        let free_qty = quantity - qty_period * buy_and_discount_qty;

                        let mut discount_qty = qty_period * rule_discount_amount;

                        if free_qty > discount_step {
                            discount_qty += free_qty - discount_step;
                        }

                        discount_amount = discount_qty * price;

                        base_discount_amount = discount_qty * base_price;
                    }
                }
                _ => {}
            }

            item_discount_amount = (item_discount_amount + discount_amount).min(price * quantity);
            item_base_discount_amount = (item_base_discount_amount + base_discount_amount).min(base_price * quantity);

            item.discount_percent = decimal(item_discount_percent);
            item.discount_amount = decimal(item_discount_amount);
            item.base_discount_amount = decimal(item_base_discount_amount);
            item.coupon_code = coupon_code.clone();

            if !applied_rule_ids.contains(&rule.id) {
                applied_rule_ids.push(rule.id);
            }

            if rule.end_other_rules {
                break;
            }
        }

        let applied = applied_rule_ids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");

        item.applied_cart_rule_ids = Some(applied);
        item.discount_amount = item.discount_amount.round(4);
        item.base_discount_amount = item.base_discount_amount.round(4);
        Ok((item, applied_rule_ids))
    }

    pub(crate) async fn preview(&mut self, items: &mut [CartItem]) -> laravel::Result<()> {
        self.calculate_cart_item_totals(items).await?;
        for item in items {
            *item = self.process(item.clone()).await?.0;
        }
        Ok(())
    }

    pub(crate) async fn discount_shipping(
        &mut self,
        rate: &mut CartShippingRate,
        items: &[CartItem],
    ) -> laravel::Result<Option<String>> {
        let saved = self.cart.applied_cart_rule_ids.clone();
        self.cart.shipping_method = Some(rate.method.clone());
        self.process_shipping_discount(rate).await?;
        self.process_free_shipping_discount(rate, items).await?;
        Ok(std::mem::replace(&mut self.cart.applied_cart_rule_ids, saved))
    }

    async fn process_shipping_discount(&mut self, selected_shipping: &mut CartShippingRate) -> laravel::Result<()> {
        let core = core::load().await?;

        let price = selected_shipping.price.unwrap_or_default();
        let base_price = selected_shipping.base_price.unwrap_or_default();

        let mut shipping_discount_amount = 0.0;
        let mut shipping_base_discount_amount = 0.0;

        let mut applied_rule_ids: Vec<u32> = Vec::new();

        for index in 0..self.cart_rules.len() {
            let rule = self.cart_rules[index].clone();

            if !self.can_process_rule(&rule).await? {
                continue;
            }

            if !self.validator.validate(&rule, RuleEntity::Cart(&self.cart)).await? {
                continue;
            }

            if !rule.apply_to_shipping {
                continue;
            }

            let rule_discount_amount = float(&rule.discount_amount);

            let mut discount_amount = 0.0;
            let mut base_discount_amount = 0.0;

            match rule.action_type.as_deref().unwrap_or_default() {
                "by_percent" => {
                    let rule_percent = rule_discount_amount.min(100.0);

                    discount_amount = (price - shipping_discount_amount) * rule_percent / 100.0;

                    base_discount_amount = (base_price - shipping_base_discount_amount) * rule_percent / 100.0;
                }
                "by_fixed" => {
                    discount_amount = core.convert_price(rule_discount_amount, None).await?;

                    base_discount_amount = rule_discount_amount;
                }
                _ => {}
            }

            shipping_discount_amount = (shipping_discount_amount + discount_amount).min(price);

            shipping_base_discount_amount = (shipping_base_discount_amount + base_discount_amount).min(base_price);

            if !applied_rule_ids.contains(&rule.id) {
                applied_rule_ids.push(rule.id);
            }

            if rule.end_other_rules {
                break;
            }
        }

        selected_shipping.discount_amount = decimal(shipping_discount_amount).round(4);
        selected_shipping.base_discount_amount = decimal(shipping_base_discount_amount).round(4);
        self.merge_applied_cart_rule_ids(&applied_rule_ids);
        Ok(())
    }

    async fn process_free_shipping_discount(
        &mut self,
        selected_shipping: &mut CartShippingRate,
        items: &[CartItem],
    ) -> laravel::Result<()> {
        let mut applied_rule_ids: Vec<u32> = Vec::new();

        let mut free_shipping_applied = false;

        for index in 0..self.cart_rules.len() {
            let rule = self.cart_rules[index].clone();

            if !rule.free_shipping {
                continue;
            }

            if !self.can_process_rule(&rule).await? {
                continue;
            }

            let mut matched = false;

            for item in items {
                if self.validator.validate(&rule, RuleEntity::CartItem(item)).await? {
                    matched = true;

                    break;
                }
            }

            if !matched {
                continue;
            }

            if !free_shipping_applied {
                selected_shipping.price = Some(0.0);
                selected_shipping.base_price = Some(0.0);
                selected_shipping.price_incl_tax = decimal(0.0);
                selected_shipping.base_price_incl_tax = decimal(0.0);
                selected_shipping.discount_amount = decimal(0.0);
                selected_shipping.base_discount_amount = decimal(0.0);
                free_shipping_applied = true;
            }

            if !applied_rule_ids.contains(&rule.id) {
                applied_rule_ids.push(rule.id);
            }

            if rule.end_other_rules {
                break;
            }
        }

        self.merge_applied_cart_rule_ids(&applied_rule_ids);
        Ok(())
    }

    /// `array_unique(array_filter(array_merge(explode(',', $cart->applied_cart_rule_ids), $ids)))`
    /// written to the cart.
    fn merge_applied_cart_rule_ids(&mut self, applied_rule_ids: &[u32]) {
        if applied_rule_ids.is_empty() {
            return;
        }
        let current = self.cart.applied_cart_rule_ids.clone().unwrap_or_default();

        let mut merged: Vec<String> = Vec::new();

        for id in current
            .split(',')
            .map(str::to_owned)
            .chain(applied_rule_ids.iter().map(u32::to_string))
        {
            if id.is_empty() || id == "0" || merged.contains(&id) {
                continue;
            }

            merged.push(id);
        }

        self.cart.applied_cart_rule_ids = Some(merged.join(","));
    }

    /// Port of `CartRule::checkCouponCode`: whether the cart's coupon belongs to an applied rule.
    async fn check_coupon_code(&self) -> laravel::Result<bool> {
        let Some(coupon_code) = self.cart.coupon_code.as_deref().filter(|code| !code.is_empty()) else {
            return Ok(true);
        };

        let coupons = CartRuleCoupon::query()
            .filter(CartRuleCoupon::code.eq(coupon_code))
            .get()
            .await?;

        let applied = self.cart.applied_cart_rule_ids.clone().unwrap_or_default();
        let applied: Vec<&str> = applied.split(',').collect();

        Ok(coupons
            .iter()
            .any(|coupon| applied.contains(&coupon.cart_rule_id.to_string().as_str())))
    }

    /// Port of `CartRule::canProcessRule`, cached per rule.
    async fn can_process_rule(&mut self, rule: &CartRule) -> laravel::Result<bool> {
        if let Some(can_process) = self.can_process_rule_cache.get(&rule.id) {
            return Ok(*can_process);
        }

        let can_process = self.resolve_can_process_rule(rule).await?;

        self.can_process_rule_cache.insert(rule.id, can_process);

        Ok(can_process)
    }

    /// Port of `CartRule::resolveCanProcessRule`: a coupon rule needs the cart's coupon with uses
    /// left, and the customer must have uses of the rule left.
    async fn resolve_can_process_rule(&self, rule: &CartRule) -> laravel::Result<bool> {
        if rule.coupon_type != 0 {
            let Some(cart_coupon_code) = self.cart.coupon_code.as_deref().filter(|code| !code.is_empty()) else {
                return Ok(false);
            };

            let coupon = CartRuleCoupon::query()
                .filter(CartRuleCoupon::cart_rule_id.eq(rule.id))
                .filter(CartRuleCoupon::code.eq(cart_coupon_code))
                .first()
                .await?;

            match coupon {
                Some(coupon) if coupon.code.as_deref() == Some(cart_coupon_code) => {
                    if coupon.usage_limit != 0 && coupon.times_used >= coupon.usage_limit {
                        return Ok(false);
                    }

                    if let Some(customer_id) = self.cart.customer_id
                        && coupon.usage_per_customer != 0
                    {
                        let coupon_usage = CartRuleCouponUsage::query()
                            .filter(CartRuleCouponUsage::cart_rule_coupon_id.eq(coupon.id))
                            .filter(CartRuleCouponUsage::customer_id.eq(customer_id))
                            .first()
                            .await?;

                        if coupon_usage
                            .is_some_and(|usage| i64::from(usage.times_used) >= i64::from(coupon.usage_per_customer))
                        {
                            return Ok(false);
                        }
                    }
                }
                _ => return Ok(false),
            }
        }

        if rule.usage_per_customer != 0 {
            let rule_customer = match self.cart.customer_id {
                Some(customer_id) => {
                    CartRuleCustomer::query()
                        .filter(CartRuleCustomer::cart_rule_id.eq(rule.id))
                        .filter(CartRuleCustomer::customer_id.eq(customer_id))
                        .first()
                        .await?
                }
                None => None,
            };

            if rule_customer.is_some_and(|rule_customer| {
                i128::from(rule_customer.times_used) >= i128::from(rule.usage_per_customer)
            }) {
                return Ok(false);
            }
        }

        Ok(true)
    }
}

/// `$rule->discount_quantity ? min($item->quantity, $rule->discount_quantity) : $item->quantity`.
fn discounted_quantity(rule: &CartRule, item: &CartItem) -> f64 {
    let quantity = f64::from(item.quantity);

    if rule.discount_quantity != 0 {
        quantity.min(f64::from(rule.discount_quantity))
    } else {
        quantity
    }
}

/// `$rule->coupon_code`: the code of the rule's primary coupon.
async fn primary_coupon_code(rule: &CartRule) -> laravel::Result<Option<String>> {
    Ok(CartRuleCoupon::query()
        .filter(CartRuleCoupon::cart_rule_id.eq(rule.id))
        .filter(CartRuleCoupon::is_primary.eq(true))
        .first()
        .await?
        .and_then(|coupon| coupon.code))
}

/// Port of `CartRule::divideDiscount`: share a parent item's discount among its children by their
/// share of its total.
async fn divide_discount(item: &CartItem) -> laravel::Result<()> {
    let discount_amount = float(&item.discount_amount);
    let base_discount_amount = float(&item.base_discount_amount);

    if discount_amount == 0.0 && base_discount_amount == 0.0 {
        return Ok(());
    }

    let base_total = float(&item.base_total);

    let children = CartItem::query()
        .filter(CartItem::parent_id.eq(item.id))
        .order_by(CartItem::id)
        .get()
        .await?;

    for mut child in children {
        let ratio = if base_total != 0.0 {
            float(&child.base_total) / base_total
        } else {
            0.0
        };

        let mut child_discount_amount = child.discount_amount.clone();
        let mut child_base_discount_amount = child.base_discount_amount.clone();

        if discount_amount != 0.0 {
            child_discount_amount = decimal(php::round(discount_amount * ratio, 4));
        }

        if base_discount_amount != 0.0 {
            child_base_discount_amount = decimal(php::round(base_discount_amount * ratio, 4));
        }

        update!(child {
            discount_amount: child_discount_amount,
            base_discount_amount: child_base_discount_amount,
        })
        .await?;
    }

    Ok(())
}
