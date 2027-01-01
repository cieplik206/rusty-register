use super::*;

type List = (&'static str, usize, &'static [&'static str], &'static [&'static str]);

/// The lists of a catalog command with the fields of their entries.
const LISTS: [List; 3] = [
    (
        "variants",
        100,
        &["sku", "options"],
        &["attributes", "translations", "price_minor", "active"],
    ),
    ("images", 200, &["id"], &["alt"]),
    (
        "tier_prices",
        100,
        &["group_id", "qty"],
        &["price_minor", "discount_percent"],
    ),
];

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
            &["special_minor", "special_from", "special_to", "tier_prices"],
        ),
        Op::CreateProduct => (
            &["reference", "sku", "type", "family_id"],
            &[
                "super_attributes",
                "attributes",
                "translations",
                "tax_category_id",
                "category_ids",
                "currency",
                "price_minor",
                "active",
                "visible_individually",
                "variants",
            ],
        ),
        Op::CreateVariants => (&["expected_revision", "reference", "variants"], &["currency"]),
        Op::UpdateProduct => (
            &["expected_revision", "reference"],
            &["attributes", "translations", "tax_category_id"],
        ),
        Op::SetCategories => (&["expected_revision", "reference", "category_ids"], &[]),
        Op::SetVisibility => (&["expected_revision", "reference", "active"], &["visible_individually"]),
        Op::AddImage => (
            &["expected_revision", "reference", "content_base64", "sha256"],
            &["file_name", "alt", "position"],
        ),
        Op::ArrangeImages => (&["expected_revision", "reference", "images"], &[]),
        Op::CreateOption => (&["reference", "name"], &["labels", "position", "swatch"]),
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
    for (list, limit, required, optional) in LISTS {
        let Some(entries) = ctx.body.get(list) else { continue };
        let entries = entries.as_array().filter(|v| v.len() <= limit).ok_or_else(invalid)?;
        if ctx.op == Op::CreateVariants && entries.is_empty() {
            return Err(invalid());
        }
        for (n, entry) in entries.iter().enumerate() {
            fields_at(entry, &format!("/{list}/{n}"), required, optional)?;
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
    fields_at(value, "", required, optional)
}

fn fields_at(value: &Value, at: &str, required: &[&str], optional: &[&str]) -> Result<()> {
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
            "components" | "lines" | "variants" | "images" | "tier_prices" => v.is_array(),
            "super_attributes" => v.as_array().is_some_and(|items| items.len() <= 10),
            "category_ids" => v.as_array().is_some_and(|items| items.len() <= 200),
            "attributes" | "translations" | "options" | "alt" | "labels" => v.is_object(),
            "active" | "visible_individually" => v.is_boolean(),
            "tax_category_id" => v.is_null() || (1..=i64::from(i32::MAX)).contains(&n),
            "group_id" => v.is_null() || (1..=i64::from(i32::MAX)).contains(&n),
            "position" => (1..=10_000).contains(&n),
            "discount_percent" => v
                .as_f64()
                .is_some_and(|p| p > 0.0 && p <= 100.0 && (p * 100.0 - (p * 100.0).round()).abs() < 1e-6),
            "type" => matches!(s, "simple" | "virtual" | "configurable"),
            "sku" => !s.is_empty() && s.chars().count() < 128,
            "sha256" => s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
            "content_base64" => !s.is_empty(),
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
            | "file_name"
            | "swatch"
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
                extra: json!({"errors":[{"pointer":format!("{at}/{k}"),"code":"invalid"}]}),
            }
            .into());
        }
    }
    Ok(())
}
