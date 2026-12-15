use super::*;

pub(super) fn validate(ctx: &Context) -> Result<()> {
    let (required, optional): (&[&str], &[&str]) = match ctx.op {
        Op::CreateCart => (&["currency", "locale"], &[]),
        Op::AddCartItem => (&["expected_revision", "variant_id", "qty"], &["components"]),
        Op::EditCartItem => (&["expected_revision", "quantity"], &[]),
        Op::SetCoupon => (&["expected_revision", "coupon"], &[]),
        Op::SetAddresses => (
            &["expected_revision", "email", "billing"],
            &["shipping", "invoice_requested", "buyer_note", "buyer"],
        ),
        Op::SelectDelivery => (&["expected_revision", "offer_id"], &["pickup_point_id"]),
        Op::SelectPayment => (&["expected_revision", "method"], &[]),
        Op::PlaceOrder => (&["expected_revision", "quote_version", "accepted_terms_version"], &[]),
        Op::CancelLines => (&["expected_revision", "reference", "lines", "reason"], &[]),
        Op::ReturnDecision => (&["expected_revision", "reference", "return_id", "decision"], &[]),
        Op::Restock => (
            &[
                "expected_revision",
                "reference",
                "return_id",
                "return_line_id",
                "qty",
                "item_id",
                "item_revision",
                "availability_revision",
            ],
            &[],
        ),
        Op::Price => (
            &["expected_revision", "reference", "currency", "price_minor"],
            &["special_minor", "special_from", "special_to"],
        ),
        Op::Advance => (
            &["expected_revision", "reference", "stage"],
            &["shipment_id", "occurred_at"],
        ),
        Op::PrepareShipment => (
            &["expected_revision", "reference", "carrier", "tracking_number"],
            &["tracking_url", "service"],
        ),
        Op::ShipLines => (
            &[
                "expected_revision",
                "reference",
                "lines",
                "source_id",
                "vendor_id",
                "carrier",
            ],
            &["tracking_number", "tracking_url", "service", "preparation_reference"],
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
    if let Some(buyer) = ctx.body.get("buyer") {
        fields(buyer, &["first_name", "last_name"], &["phone"])?;
    }
    for k in ["billing", "shipping"] {
        if let Some(addr) = ctx.body.get(k) {
            if (addr.get("apartment_number").is_some() && addr.get("house_number").is_none())
                || (k == "shipping" && addr.get("vat_id").is_some())
            {
                return Err(invalid());
            }
            fields(
                addr,
                &["name", "street", "city", "postal_code", "country"],
                &[
                    "phone",
                    "state",
                    "company_name",
                    "vat_id",
                    "email",
                    "house_number",
                    "apartment_number",
                ],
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
            "item_revision" | "expected_revision" | "availability_revision" => (1..=9_007_199_254_740_991).contains(&n),
            "coupon" => v.is_null() || (!s.trim().is_empty() && s.len() <= 128 && !s.contains(char::is_control)),
            "on_hand" | "quantity" => (0..=i64::from(i32::MAX)).contains(&n),
            "price_minor" | "special_minor" => {
                (k == "special_minor" && v.is_null()) || (1..=99_999_999_999).contains(&n)
            }
            "special_from" | "special_to" => s.parse::<laravel::time::civil::Date>().is_ok(),
            "qty" => (1..=i64::from(i32::MAX)).contains(&n),
            "delta" => n != 0 && n.unsigned_abs() <= i32::MAX as u64,
            "tracking_url" => {
                s.len() <= 2048
                    && url::Url::parse(s).is_ok_and(|u| {
                        u.scheme() == "https" && u.has_host() && u.username().is_empty() && u.password().is_none()
                    })
            }
            "stage" => matches!(
                s,
                "accepted"
                    | "waiting_for_stock"
                    | "on_hold"
                    | "picking"
                    | "packed"
                    | "ready"
                    | "dispatched"
                    | "delivered"
            ),
            "occurred_at" | "counted_at" => s.parse::<laravel::time::Timestamp>().is_ok(),
            "buyer_note" => s.chars().count() <= 1000 && v.is_string() && !s.contains('\0'),
            "invoice_requested" | "acknowledge_shortage" => v.is_boolean(),
            "components" | "lines" => v.is_array(),
            "shipping" | "billing" | "buyer" => v.is_object(),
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
            "preparation_reference"
            | "reference"
            | "reason"
            | "service"
            | "carrier"
            | "decision"
            | "tracking_number"
            | "name"
            | "street"
            | "city"
            | "postal_code"
            | "phone"
            | "state"
            | "locale"
            | "first_name"
            | "last_name"
            | "company_name"
            | "vat_id"
            | "house_number"
            | "apartment_number" => {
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
