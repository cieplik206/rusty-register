//! Port of `packages/Webkul/CartRule/src/Repositories/CartRuleRepository.php` and
//! `CartRuleCouponRepository.php`.

use laravel::db::{self, Values, col};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{Map, Value, json};

use crate::catalog_rule::catalog_rules::{
    attribute_families, attribute_options, cast, category_tree, condition_product_attributes, filter_bool, ids,
    is_given, php_int, pivot_rows, rma_rules, tax_categories,
};
use crate::data_grid::GridRow;
use crate::models::cart_rule::{CartRule, CartRuleCoupon};
use crate::support::core;
use crate::support::core::config::{self, display};
use crate::support::core::repositories::{
    RepositoryEntityCreated, RepositoryEntityDeleted, RepositoryEntityUpdated, fill,
};
use crate::support::translator::trans;

const REPOSITORY: &str = "Webkul\\CartRule\\Repositories\\CartRuleRepository";

const COUPON_REPOSITORY: &str = "Webkul\\CartRule\\Repositories\\CartRuleCouponRepository";

/// `CartRule::$fillable`.
const FILLABLE: [&str; 22] = [
    "name",
    "description",
    "starts_from",
    "ends_till",
    "status",
    "coupon_type",
    "use_auto_generation",
    "usage_per_customer",
    "uses_per_coupon",
    "times_used",
    "condition_type",
    "conditions",
    "actions",
    "end_other_rules",
    "uses_attribute_conditions",
    "action_type",
    "discount_amount",
    "discount_quantity",
    "discount_step",
    "apply_to_shipping",
    "free_shipping",
    "sort_order",
];

/// `CartRuleCouponRepository::$charset`.
const CHARSET: [(&str, &str); 3] = [
    ("alphanumeric", "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"),
    ("alphabetical", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
    ("numeric", "0123456789"),
];

/// `fill($data)` of a cart rule through its mutators (`setStatusAttribute` and the rest).
fn values(data: &Value) -> Values {
    let int_or = |value: &Value, default: i64| if is_given(value) { php_int(value) } else { default };

    FILLABLE
        .iter()
        .filter_map(|column| Some((*column, data.get(column)?)))
        .fold(Values::new(), |values, (column, value)| match column {
            "status"
            | "use_auto_generation"
            | "end_other_rules"
            | "uses_attribute_conditions"
            | "apply_to_shipping"
            | "free_shipping" => values.set(column, filter_bool(value)),
            "starts_from" | "ends_till" if !is_given(value) => values.set(column, None::<String>),
            "usage_per_customer" | "uses_per_coupon" | "times_used" | "sort_order" => {
                values.set(column, int_or(value, 0))
            }
            "discount_quantity" => values.set(column, int_or(value, 1)),
            "discount_amount" if !is_given(value) => values.set(column, 0),
            "discount_step" if !is_given(value) => values.set(column, "1"),
            _ => fill::set(values, column, value),
        })
}

/// `$data[$key] ?? $default`.
fn get_or(data: &Value, key: &str, default: Value) -> Value {
    match data.get(key) {
        None | Some(Value::Null) => default,
        Some(value) => value.clone(),
    }
}

/// `CartRuleCoupon::$fillable` of a coupon through its mutators: blank limits become `0` and a
/// blank expiry none.
fn coupon_values(data: &Value) -> Values {
    [
        "code",
        "usage_limit",
        "usage_per_customer",
        "times_used",
        "type",
        "cart_rule_id",
        "expired_at",
        "is_primary",
    ]
    .iter()
    .filter_map(|column| Some((*column, data.get(column)?)))
    .fold(Values::new(), |values, (column, value)| match column {
        "usage_limit" | "usage_per_customer" | "times_used" => {
            values.set(column, if is_given(value) { php_int(value) } else { 0 })
        }
        "expired_at" if !is_given(value) => values.set(column, None::<String>),
        "is_primary" => values.set(column, config::is_truthy(value)),
        _ => fill::set(values, column, value),
    })
}

/// `CartRuleCouponRepository::create($data)`.
async fn create_coupon(data: &Value) -> laravel::Result<u32> {
    let id = db::table("cart_rule_coupons")
        .insert_get_id(
            coupon_values(data)
                .set("created_at", laravel::now())
                .set("updated_at", laravel::now()),
            "id",
        )
        .await?;
    let id = u64::try_from(id).unwrap_or_default();

    RepositoryEntityCreated {
        repository: COUPON_REPOSITORY,
        id,
    }
    .dispatch()
    .await?;

    Ok(u32::try_from(id).unwrap_or_default())
}

/// `CartRuleCouponRepository::update($data, $id)`.
async fn update_coupon(data: &Value, id: u32) -> laravel::Result<()> {
    db::table("cart_rule_coupons")
        .filter(col("id").eq(id))
        .update(coupon_values(data).set("updated_at", laravel::now()))
        .await?;

    RepositoryEntityUpdated {
        repository: COUPON_REPOSITORY,
        id: id.into(),
    }
    .dispatch()
    .await?;

    Ok(())
}

/// `CartRuleCouponRepository::deleteWhere(['is_primary' => 1, 'cart_rule_id' => $id])`.
async fn delete_primary_coupon(cart_rule_id: u32) -> laravel::Result<()> {
    db::table("cart_rule_coupons")
        .filter(col("is_primary").eq(true))
        .filter(col("cart_rule_id").eq(cart_rule_id))
        .delete()
        .await?;

    RepositoryEntityDeleted {
        repository: COUPON_REPOSITORY,
        id: 0,
    }
    .dispatch()
    .await?;

    Ok(())
}

/// The primary coupon `create` and `update` write for a rule with a specific coupon.
fn primary_coupon(data: &Value) -> Value {
    json!({
        "code": data.get("coupon_code").cloned().unwrap_or(Value::Null),
        "usage_limit": get_or(data, "uses_per_coupon", json!(0)),
        "usage_per_customer": get_or(data, "usage_per_customer", json!(0)),
        "expired_at": get_or(data, "ends_till", Value::Null),
    })
}

/// `$data[$key]` as PHP's `if` reads it.
fn truthy(data: &Value, key: &str) -> bool {
    data.get(key).is_some_and(config::is_truthy)
}

/// Port of `CartRuleRepository::create`: the rule with its channels, customer groups and, for a
/// specific coupon, its primary coupon.
pub async fn create(data: &Value) -> laravel::Result<CartRule> {
    let id = db::table("cart_rules")
        .insert_get_id(
            values(data)
                .set("created_at", laravel::now())
                .set("updated_at", laravel::now()),
            "id",
        )
        .await?;
    let id = u32::try_from(id).unwrap_or_default();

    RepositoryEntityCreated {
        repository: REPOSITORY,
        id: id.into(),
    }
    .dispatch()
    .await?;

    let cart_rule = CartRule::find_or_fail(id).await?;

    cart_rule.cart_rule_channels().sync(ids(data, "channels")).await?;
    cart_rule
        .cart_rule_customer_groups()
        .sync(ids(data, "customer_groups"))
        .await?;

    if truthy(data, "coupon_type") && !truthy(data, "use_auto_generation") {
        let mut coupon = primary_coupon(data);
        coupon["cart_rule_id"] = json!(id);
        coupon["is_primary"] = json!(1);

        create_coupon(&coupon).await?;
    }

    Ok(cart_rule)
}

/// Port of `CartRuleRepository::update`: the rule with its channels, customer groups and coupons.
pub async fn update(data: &Value, id: u32) -> laravel::Result<CartRule> {
    let mut data = data.clone();
    if let Value::Object(map) = &mut data
        && map.get("conditions").is_none_or(Value::is_null)
    {
        map.insert("conditions".to_owned(), json!([]));
    }

    CartRule::find_or_fail(id).await?;

    db::table("cart_rules")
        .filter(col("id").eq(id))
        .update(values(&data).set("updated_at", laravel::now()))
        .await?;

    RepositoryEntityUpdated {
        repository: REPOSITORY,
        id: id.into(),
    }
    .dispatch()
    .await?;

    let cart_rule = CartRule::find_or_fail(id).await?;

    cart_rule.cart_rule_channels().sync(ids(&data, "channels")).await?;
    cart_rule
        .cart_rule_customer_groups()
        .sync(ids(&data, "customer_groups"))
        .await?;

    if !truthy(&data, "coupon_type") {
        delete_primary_coupon(id).await?;
    } else if !truthy(&data, "use_auto_generation") {
        let existing = CartRuleCoupon::query()
            .filter(CartRuleCoupon::is_primary.eq(true))
            .filter(CartRuleCoupon::cart_rule_id.eq(id))
            .first()
            .await?;

        let mut coupon = primary_coupon(&data);

        match existing {
            Some(existing) => update_coupon(&coupon, existing.id).await?,
            None => {
                coupon["cart_rule_id"] = json!(id);
                coupon["is_primary"] = json!(1);

                create_coupon(&coupon).await?;
            }
        }
    } else {
        delete_primary_coupon(id).await?;

        // `->where('cart_rule_id', $id)->update([...])`: a query, past the model's mutators.
        let values = [
            ("usage_limit", get_or(&data, "uses_per_coupon", json!(0))),
            ("usage_per_customer", get_or(&data, "usage_per_customer", json!(0))),
            ("expired_at", get_or(&data, "ends_till", Value::Null)),
        ]
        .iter()
        .fold(Values::new(), |values, (column, value)| {
            fill::set(values, column, value)
        });

        db::table("cart_rule_coupons")
            .filter(col("cart_rule_id").eq(id))
            .update(values.set("updated_at", laravel::now()))
            .await?;
    }

    Ok(cart_rule)
}

/// `CartRuleRepository::delete($id)`: the coupons, channels, customer groups and labels go with
/// the rule by their foreign keys' `ON DELETE CASCADE`.
pub async fn delete(id: u32) -> laravel::Result<()> {
    db::table("cart_rules").filter(col("id").eq(id)).delete().await?;

    RepositoryEntityDeleted {
        repository: REPOSITORY,
        id: id.into(),
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Port of `CartRuleController::copy`'s `replicate()`: an inactive copy of the rule named
/// "Copy of …", offered on the same channels to the same customer groups.
pub async fn copy(id: u32) -> laravel::Result<u32> {
    let rule = CartRule::find_or_fail(id).await?;

    let name = trans(
        "admin::app.marketing.promotions.cart-rules.index.datagrid.copy-of",
        &[("value", rule.name.as_deref().unwrap_or_default())],
    );

    let values = Values::new()
        .set("name", name)
        .set("description", rule.description.clone())
        .set("starts_from", rule.starts_from)
        .set("ends_till", rule.ends_till)
        .set("status", false)
        .set("coupon_type", rule.coupon_type)
        .set("use_auto_generation", rule.use_auto_generation)
        .set("usage_per_customer", rule.usage_per_customer)
        .set("uses_per_coupon", rule.uses_per_coupon)
        .set("times_used", rule.times_used)
        .set("condition_type", rule.condition_type)
        .set("conditions", rule.conditions.clone())
        .set("end_other_rules", rule.end_other_rules)
        .set("uses_attribute_conditions", rule.uses_attribute_conditions)
        .set("action_type", rule.action_type.clone())
        .set("discount_amount", rule.discount_amount)
        .set("discount_quantity", rule.discount_quantity)
        .set("discount_step", rule.discount_step.clone())
        .set("apply_to_shipping", rule.apply_to_shipping)
        .set("free_shipping", rule.free_shipping)
        .set("sort_order", rule.sort_order)
        .set("created_at", laravel::now())
        .set("updated_at", laravel::now());

    let copy_id = db::table("cart_rules").insert_get_id(values, "id").await?;
    let copy_id = u32::try_from(copy_id).unwrap_or_default();

    let channel_ids: Vec<u32> = db::table("cart_rule_channels")
        .filter(col("cart_rule_id").eq(id))
        .pluck("channel_id")
        .await?;
    let customer_group_ids: Vec<u32> = db::table("cart_rule_customer_groups")
        .filter(col("cart_rule_id").eq(id))
        .pluck("customer_group_id")
        .await?;

    let copy = CartRule::find_or_fail(copy_id).await?;

    copy.cart_rule_channels().sync(channel_ids).await?;
    copy.cart_rule_customer_groups().sync(customer_group_ids).await?;

    Ok(copy_id)
}

/// The cart rule as its edit page reads `$cartRule`: its columns as stored, cast as the model
/// casts them, with its primary coupon's code, its channels and its customer groups.
pub async fn view_data(id: u32) -> laravel::Result<Value> {
    let Some(GridRow(mut rule)) = db::table("cart_rules")
        .filter(col("id").eq(id))
        .first::<GridRow>()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    cast(
        &mut rule,
        &[
            "status",
            "use_auto_generation",
            "end_other_rules",
            "uses_attribute_conditions",
            "apply_to_shipping",
            "free_shipping",
        ],
        &[
            "coupon_type",
            "condition_type",
            "usage_per_customer",
            "uses_per_coupon",
            "times_used",
            "discount_quantity",
            "sort_order",
        ],
    );

    // `getCouponCodeAttribute()`: the primary coupon's code.
    let coupon_code = CartRuleCoupon::query()
        .filter(CartRuleCoupon::is_primary.eq(true))
        .filter(CartRuleCoupon::cart_rule_id.eq(id))
        .first()
        .await?
        .and_then(|coupon| coupon.code);

    let channels = pivot_rows("cart_rule_channels", "cart_rule_id", id, "channel_id", "channels").await?;
    let customer_groups = pivot_rows(
        "cart_rule_customer_groups",
        "cart_rule_id",
        id,
        "customer_group_id",
        "customer_groups",
    )
    .await?;

    rule.insert("coupon_code".to_owned(), json!(coupon_code));
    rule.insert("cart_rule_channels".to_owned(), Value::Array(channels));
    rule.insert("cart_rule_customer_groups".to_owned(), Value::Array(customer_groups));

    Ok(Value::Object(rule))
}

/// Port of `CartRuleCouponRepository::generateCoupons`: `coupon_qty` coupons of the rule, their
/// codes `code_length` random characters of the `code_format` between the prefix and suffix.
pub async fn generate_coupons(data: &Value, cart_rule_id: u32) -> laravel::Result<()> {
    let cart_rule = CartRule::find_or_fail(cart_rule_id).await?;

    let quantity = data.get("coupon_qty").map(php_int).unwrap_or_default();
    let length = data.get("code_length").map(php_int).unwrap_or_default();
    let format = data.get("code_format").map(display).unwrap_or_default();
    let prefix = data.get("code_prefix").map(display).unwrap_or_default();
    let suffix = data.get("code_suffix").map(display).unwrap_or_default();

    for _ in 0..quantity {
        let code = format!("{prefix}{}{suffix}", random_string(&format, length)?);

        create_coupon(&json!({
            "cart_rule_id": cart_rule_id,
            "code": code,
            "usage_limit": cart_rule.uses_per_coupon,
            "usage_per_customer": cart_rule.usage_per_customer,
            "is_primary": 0,
            "expired_at": cart_rule.ends_till.map(|ends_till| crate::support::php::date(
                "Y-m-d H:i:s",
                &ends_till.in_tz(&crate::support::php::timezone()).unwrap_or_else(|_| ends_till.in_tz("UTC").expect("UTC is a time zone")),
            )),
        }))
        .await?;
    }

    Ok(())
}

/// `getRandomString($format, $length)`: a format without a charset fails as PHP's undefined index.
fn random_string(format: &str, length: i64) -> laravel::Result<String> {
    let Some((_, charset)) = CHARSET.iter().find(|(name, _)| *name == format) else {
        return Err(laravel::Error::msg(format!("Undefined array key \"{format}\"")));
    };

    let charset: Vec<char> = charset.chars().collect();
    let random = SystemRandom::new();
    let mut code = String::new();

    for _ in 0..length.max(0) {
        let mut bytes = [0u8; 4];
        random
            .fill(&mut bytes)
            .map_err(|_| laravel::Error::msg("no random bytes"))?;

        code.push(charset[u32::from_le_bytes(bytes) as usize % charset.len()]);
    }

    Ok(code)
}

/// `CartRuleCouponRepository::delete($id)`.
pub async fn delete_coupon(id: u32) -> laravel::Result<()> {
    CartRuleCoupon::find_or_fail(id).await?;

    db::table("cart_rule_coupons").filter(col("id").eq(id)).delete().await?;

    RepositoryEntityDeleted {
        repository: COUPON_REPOSITORY,
        id: id.into(),
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Port of `CartRuleRepository::getConditionAttributes`.
pub async fn condition_attributes() -> laravel::Result<Value> {
    let label = |key: &str| trans(&format!("admin::app.marketing.promotions.cart-rules.create.{key}"), &[]);

    let categories = category_tree().await?;

    let mut product_children = vec![
        json!({ "key": "product|category_ids", "type": "multiselect", "label": label("categories"), "options": categories }),
        json!({ "key": "product|children::category_ids", "type": "multiselect", "label": label("children-categories"), "options": categories }),
        json!({ "key": "product|parent::category_ids", "type": "multiselect", "label": label("parent-categories"), "options": categories }),
        json!({ "key": "product|attribute_family_id", "type": "select", "label": label("attribute-family"), "options": attribute_families().await? }),
    ];

    for attribute in condition_product_attributes().await? {
        let code = attribute.get("code").map(display).unwrap_or_default();
        let kind = attribute.get("type").cloned().unwrap_or(Value::Null);
        let name = attribute.get("name").map(display).unwrap_or_default();

        let options = match code.as_str() {
            "tax_category_id" => tax_categories().await?,
            "rma_rule_id" => rma_rules().await?,
            _ => attribute_options(&attribute, false).await?,
        };

        product_children.push(json!({
            "key": format!("product|{code}"),
            "type": kind,
            "label": attribute.get("name").cloned().unwrap_or(Value::Null),
            "options": options,
        }));
        product_children.push(json!({
            "key": format!("product|children::{code}"),
            "type": kind,
            "label": trans(
                "admin::app.marketing.promotions.cart-rules.create.attribute-name-children-only",
                &[("attribute_name", &name)],
            ),
            "options": options,
        }));
        product_children.push(json!({
            "key": format!("product|parent::{code}"),
            "type": kind,
            "label": trans(
                "admin::app.marketing.promotions.cart-rules.create.attribute-name-parent-only",
                &[("attribute_name", &name)],
            ),
            "options": options,
        }));
    }

    Ok(json!([
        {
            "key": "cart",
            "label": label("cart-attribute"),
            "children": [
                { "key": "cart|base_sub_total", "type": "price", "label": label("subtotal") },
                { "key": "cart|items_qty", "type": "integer", "label": label("total-items-qty") },
                { "key": "cart|payment_method", "type": "select", "options": payment_methods().await?, "label": label("payment-method") },
                { "key": "cart|shipping_method", "type": "select", "options": shipping_methods().await?, "label": label("shipping-method") },
                { "key": "cart|postcode", "type": "text", "label": label("shipping-postcode") },
                { "key": "cart|state", "type": "select", "options": grouped_states_by_countries().await?, "label": label("shipping-state") },
                { "key": "cart|country", "type": "select", "options": countries().await?, "label": label("shipping-country") },
            ],
        },
        {
            "key": "cart_item",
            "label": label("cart-item-attribute"),
            "children": [
                { "key": "cart_item|base_price", "type": "price", "label": label("price-in-cart") },
                { "key": "cart_item|quantity", "type": "integer", "label": label("qty-in-cart") },
                { "key": "cart_item|base_total_weight", "type": "decimal", "label": label("total-weight") },
                { "key": "cart_item|base_total", "type": "price", "label": label("subtotal") },
                { "key": "cart_item|additional", "type": "text", "label": label("additional") },
            ],
        },
        {
            "key": "product",
            "label": label("product-attribute"),
            "children": product_children,
        },
    ]))
}

/// `getCountries()`.
async fn countries() -> laravel::Result<Value> {
    Ok(Value::Array(
        db::table("countries")
            .get::<GridRow>()
            .await?
            .into_iter()
            .map(|GridRow(country)| {
                json!({
                    "id": country.get("code").cloned().unwrap_or(Value::Null),
                    "admin_name": country.get("name").cloned().unwrap_or(Value::Null),
                })
            })
            .collect(),
    ))
}

/// `groupedStatesByCountries()`: the countries with states, each with its `country_states` rows
/// as `$collection->where()` keeps them, keyed by their position among all the states.
async fn grouped_states_by_countries() -> laravel::Result<Value> {
    let countries = db::table("countries").get::<GridRow>().await?;
    let states: Vec<Map<String, Value>> = db::table("country_states")
        .get::<GridRow>()
        .await?
        .into_iter()
        .map(|GridRow(state)| state)
        .collect();

    let mut collection = Vec::new();

    for GridRow(country) in countries {
        let own: Map<String, Value> = states
            .iter()
            .enumerate()
            .filter(|(_, state)| state.get("country_id") == country.get("id"))
            .map(|(index, state)| (index.to_string(), Value::Object(state.clone())))
            .collect();

        if own.is_empty() {
            continue;
        }

        // `json_encode` writes a collection keyed from 0 in order as a list.
        let is_list = own
            .keys()
            .enumerate()
            .all(|(position, key)| key == &position.to_string());
        let states = if is_list {
            Value::Array(own.into_iter().map(|(_, state)| state).collect())
        } else {
            Value::Object(own)
        };

        collection.push(json!({
            "id": country.get("code").cloned().unwrap_or(Value::Null),
            "admin_name": country.get("name").cloned().unwrap_or(Value::Null),
            "states": states,
        }));
    }

    Ok(Value::Array(collection))
}

/// `getShippingMethods()`: every carrier of `config('carriers')` with its configured title.
async fn shipping_methods() -> laravel::Result<Value> {
    let core = core::load().await?;

    Ok(Value::Array(
        config::get("carriers")
            .and_then(Value::as_object)
            .map(|carriers| {
                carriers
                    .iter()
                    .map(|(code, carrier)| {
                        let code = carrier.get("code").map(display).unwrap_or_else(|| code.clone());
                        let title = core.config_data(&format!("sales.carriers.{code}.title"));

                        json!({ "id": code, "admin_name": title })
                    })
                    .collect()
            })
            .unwrap_or_default(),
    ))
}

/// `getPaymentMethods()`: the methods packages register, each with its title, then the methods
/// orders were paid with or rules already test for whose package is since disabled or removed, so
/// a rule naming one still shows its condition and keeps it when saved.
async fn payment_methods() -> laravel::Result<Value> {
    let core = core::load().await?;
    let mut options: Vec<(String, String)> = Vec::new();
    let mut add = |code: String, title: String| {
        if !code.is_empty() && !options.iter().any(|(known, _)| *known == code) {
            options.push((code, title));
        }
    };

    for gateway in crate::payment::gateways::all() {
        let listed = gateway.listing().await?.title;
        let title = crate::payment::display_title(&core, gateway.code(), Some(&listed));
        add(gateway.code().to_owned(), title);
    }

    let paid_with = db::table("order_payment")
        .select([col("method")])
        .add_select([db::raw!("MAX(method_title) as title")])
        .group_by(["method"])
        .order_by(col("method").asc())
        .get::<GridRow>()
        .await?;
    for GridRow(row) in paid_with {
        let code = display(row.get("method").unwrap_or(&Value::Null));
        let title = crate::payment::display_title(&core, &code, row.get("title").and_then(Value::as_str));
        add(code, title);
    }

    for rule in CartRule::query().get().await? {
        for condition in rule.conditions.iter().filter_map(Value::as_array).flatten() {
            if condition["attribute"] == "cart|payment_method" {
                let code = display(&condition["value"]);
                let title = crate::payment::display_title(&core, &code, None);
                add(code, title);
            }
        }
    }

    Ok(Value::Array(
        options
            .into_iter()
            .map(|(code, title)| json!({ "id": code, "admin_name": title }))
            .collect(),
    ))
}
