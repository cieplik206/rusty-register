use super::*;
use crate::models::sales::{Order, OrderItem};
use laravel::numeric::Decimal;
use orders::money;

fn minor(money: &Value) -> Result<i64> {
    money["amount_minor"].as_i64().ok_or_else(invalid)
}

pub(super) fn line(i: &OrderItem, code: &str, base: bool) -> Result<Value> {
    let (price, unit_gross, net, gross, discount, tax) = if base {
        (
            &i.base_price,
            &i.base_price_incl_tax,
            &i.base_total,
            &i.base_total_incl_tax,
            &i.base_discount_amount,
            &i.base_tax_amount,
        )
    } else {
        (
            &i.price,
            &i.price_incl_tax,
            &i.total,
            &i.total_incl_tax,
            &i.discount_amount,
            &i.tax_amount,
        )
    };
    // Orders recorded without a gross total still have its parts.
    let gross = if gross.is_zero() {
        net + tax.clone().unwrap_or_default()
    } else {
        gross.clone()
    };
    // What the buyer paid decides. The net is the rest of it, so the rounded parts still make the whole.
    let final_gross = money(Some(&(gross - discount.clone().unwrap_or_default())), code)?;
    let vat = money(tax.as_ref(), code)?;
    let mut final_net = final_gross.clone();
    final_net["amount_minor"] = json!(minor(&final_gross)? - minor(&vat)?);
    Ok(
        json!({"unit_net":money(Some(price),code)?,"unit_gross":money(Some(unit_gross),code)?,
        "net":money(Some(net),code)?,"discount":money(discount.as_ref(),code)?,"vat":vat,
        "final_net":final_net,"final_gross":final_gross}),
    )
}

pub(super) fn totals(order: &Order, lines: &Value, code: &str, base: bool, fee: &Decimal) -> Result<Value> {
    let (shipping, shipping_tax, shipping_discount, tax, discount, grand, key) = if base {
        (
            &order.base_shipping_amount_incl_tax,
            &order.base_shipping_tax_amount,
            &order.base_shipping_discount_amount,
            &order.base_tax_amount,
            &order.base_discount_amount,
            &order.base_grand_total,
            "base_amounts",
        )
    } else {
        (
            &order.shipping_amount_incl_tax,
            &order.shipping_tax_amount,
            &order.shipping_discount_amount,
            &order.tax_amount,
            &order.discount_amount,
            &order.grand_total,
            "amounts",
        )
    };
    let shipping_due = shipping - shipping_discount.clone().unwrap_or_default();
    let delivery = money(Some(&shipping_due), code)?;
    let total = money(grand.as_ref(), code)?;
    let fee = money(Some(fee), code)?;
    let mut goods = 0_i64;
    let mut line_discounts = 0_i64;
    let delivery_vat = money(Some(shipping_tax), code)?;
    let vat = money(tax.as_ref(), code)?;
    let mut vat_difference = minor(&vat)? - minor(&delivery_vat)?;
    for line in lines.as_array().ok_or_else(invalid)? {
        goods = goods
            .checked_add(minor(&line[key]["final_gross"])?)
            .ok_or_else(invalid)?;
        line_discounts = line_discounts
            .checked_add(minor(&line[key]["discount"])?)
            .ok_or_else(invalid)?;
        vat_difference -= minor(&line[key]["vat"])?;
    }
    let discounts = money(discount.as_ref(), code)?;
    let delivery_discount = money(shipping_discount.as_ref(), code)?;
    let residual = discounts["amount_minor"].as_i64().unwrap_or_default()
        - delivery_discount["amount_minor"].as_i64().unwrap_or_default()
        - line_discounts;
    let difference = total["amount_minor"].as_i64().unwrap_or_default()
        - delivery["amount_minor"].as_i64().unwrap_or_default()
        - fee["amount_minor"].as_i64().unwrap_or_default()
        - goods
        + residual;
    Ok(
        json!({"delivery_gross":money(Some(shipping),code)?,"delivery_vat":delivery_vat,
        "delivery_discount":delivery_discount,"delivery_final":delivery,"discount":discounts,
        "unallocated_discount_minor":residual,"payment_fee":fee,"vat":vat,"vat_difference_minor":vat_difference,
        "difference_minor":difference,"total":total}),
    )
}
