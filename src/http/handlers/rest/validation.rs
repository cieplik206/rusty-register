use super::*;

pub(super) fn validate(ctx: &Context) -> Result<()> {
    let (required, optional): (&[&str], &[&str]) = match ctx.op {
        Op::CreateCart => (&["currency", "locale"], &[]),
        Op::AddCartItem => (&["expected_revision", "variant_id", "qty"], &["components"]),
        Op::EditCartItem => (&["expected_revision", "quantity"], &[]),
        Op::SetCoupon => (&["expected_revision", "coupon"], &[]),
        Op::SetAddresses => (&["expected_revision", "email", "billing"], &["shipping"]),
        Op::SelectDelivery => (&["expected_revision", "offer_id"], &["pickup_point_id"]),
        Op::SelectPayment => (&["expected_revision", "method"], &[]),
        Op::PlaceOrder => (&["expected_revision", "quote_version", "accepted_terms_version"], &[]),
        Op::CancelLines => (&["expected_revision", "reference", "lines", "reason"], &[]),
        Op::ShipLines => (
            &[
                "expected_revision",
                "reference",
                "lines",
                "source_id",
                "vendor_id",
                "carrier",
            ],
            &["tracking_number"],
        ),
        Op::InvoiceLines => (&["expected_revision", "reference", "lines", "series"], &[]),
        Op::CountSourceItem => (
            &["on_hand", "reference", "reason", "counted_at"],
            &["acknowledge_shortage", "availability_revision"],
        ),
        Op::AdjustSourceItem => (&["delta", "reference", "reason"], &[]),
        _ => return Err(invalid()),
    };
    fields(&ctx.body, required, optional)?;
    if let Some(lines) = ctx.body.get("lines") {
        let entries = lines
            .as_array()
            .filter(|v| (1..=100).contains(&v.len()))
            .ok_or_else(invalid)?;
        let mut unique = std::collections::BTreeSet::new();
        for line in entries {
            fields(line, &["order_line_id", "qty"], &[])?;
            if !unique.insert(line["order_line_id"].as_str().ok_or_else(invalid)?) {
                return Err(invalid());
            }
        }
    }
    for k in ["billing", "shipping"] {
        if let Some(addr) = ctx.body.get(k) {
            fields(
                addr,
                &["name", "street", "city", "postal_code", "country"],
                &["phone", "state"],
            )?;
        }
    }
    if let Some(parts) = ctx.body.get("components") {
        for part in parts
            .as_array()
            .filter(|v| (1..=50).contains(&v.len()))
            .ok_or_else(invalid)?
        {
            fields(part, &["option_id", "variant_id", "qty"], &[])?;
        }
    }
    if ctx.body["acknowledge_shortage"] == true && ctx.body["availability_revision"].is_null() {
        return Err(invalid());
    }
    Ok(())
}

fn fields(value: &Value, required: &[&str], optional: &[&str]) -> Result<()> {
    let fields = value.as_object().ok_or_else(invalid)?;
    if required.iter().any(|k| !fields.contains_key(*k)) {
        return Err(invalid());
    }
    for (k, v) in fields {
        let k = k.as_str();
        if !required.contains(&k) && !optional.contains(&k) {
            return Err(invalid());
        }
        let n = v.as_i64().unwrap_or(i64::MIN);
        let s = v.as_str().unwrap_or_default();
        let valid = match k {
            "expected_revision" | "availability_revision" => (1..=9_007_199_254_740_991).contains(&n),
            "coupon" => v.is_null() || (!s.trim().is_empty() && s.len() <= 128 && !s.contains(char::is_control)),
            "on_hand" | "quantity" => (0..=i64::from(i32::MAX)).contains(&n),
            "qty" => (1..=i64::from(i32::MAX)).contains(&n),
            "delta" => n != 0 && n.unsigned_abs() <= i32::MAX as u64,
            "counted_at" => s.parse::<laravel::time::Timestamp>().is_ok(),
            "acknowledge_shortage" => v.is_boolean(),
            "components" | "lines" => v.is_array(),
            "shipping" | "billing" => v.is_object(),
            "quote_version" => s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()),
            "currency" | "country" => {
                s.len() == if k == "currency" { 3 } else { 2 } && s.bytes().all(|b| b.is_ascii_uppercase())
            }
            "email" => {
                s.len() <= 254
                    && !s.contains(char::is_whitespace)
                    && s.split_once('@')
                        .is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@'))
            }
            "reference" | "reason" | "tracking_number" | "name" | "street" | "city" | "postal_code" | "phone"
            | "state" | "locale" => {
                !s.trim().is_empty()
                    && !s.contains(char::is_control)
                    && s.chars().count()
                        <= match k {
                            "locale" => 24,
                            "reason" => 240,
                            "street" => 200,
                            "phone" | "postal_code" => 32,
                            _ => 128,
                        }
            }
            _ => valid_id(s),
        };
        if !valid {
            return Err(Problem {
                status: 422,
                code: "invalid_input",
                extra: json!({"errors":[{"pointer":format!("/{k}"),"code":"invalid"}]}),
            }
            .into());
        }
    }
    Ok(())
}
