use crate::{sales::reservations, support::core};
use laravel::Result;
use laravel::{db, prelude::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

mod access;
mod amounts;
mod catalog;
mod changes;
mod commands;
mod dictionaries;
mod fulfillment;
mod images;
mod inventory;
mod orders;
mod products;
mod returns;
mod shop;
mod transactions;
mod validation;
mod values;
mod webhooks;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Token,
    ShowProduct,
    ListProducts,
    AdminProduct,
    Price,
    CreateProduct,
    CreateVariants,
    UpdateProduct,
    SetCategories,
    SetVisibility,
    AddImage,
    ArrangeImages,
    CreateOption,
    ListCategories,
    ListFamilies,
    ListFamilyAttributes,
    ListTaxCategories,
    ListCustomerGroups,
    IssueGuestSession,
    CreateCart,
    ShowCart,
    AddCartItem,
    EditCartItem,
    SetCoupon,
    SetAddresses,
    ListDeliveryOptions,
    SelectDelivery,
    ListPaymentOptions,
    SelectPayment,
    ShowQuote,
    PlaceOrder,
    ShowCustomerOrder,
    ShowAttempt,
    ListOrders,
    ShowOrder,
    ShowContact,
    Transactions,
    Reservations,
    ListReturns,
    ReturnDecision,
    Restock,
    Operation,
    CancelLines,
    ShipLines,
    ListShipments,
    PrepareShipment,
    Advance,
    InvoiceLines,
    ListInventory,
    ShowSourceItem,
    CountSourceItem,
    AdjustSourceItem,
    ShowAvailability,
    StartFeed,
    ListChanges,
    ShowDocument,
    ShowMovement,
}
impl Op {
    fn scopes(self) -> &'static [&'static str] {
        match self {
            Self::Reservations => &["inventory:read", "orders:read"],
            Self::ListProducts
            | Self::AdminProduct
            | Self::ListCategories
            | Self::ListFamilies
            | Self::ListFamilyAttributes
            | Self::ListTaxCategories
            | Self::ListCustomerGroups => &["products:read"],
            Self::CreateProduct
            | Self::CreateVariants
            | Self::UpdateProduct
            | Self::SetCategories
            | Self::SetVisibility
            | Self::CreateOption => &["products:read", "products:write"],
            Self::AddImage | Self::ArrangeImages => &["products:read", "media:write"],
            Self::Price => &["products:read", "prices:write"],
            Self::ListReturns => &["orders:read"],
            Self::ReturnDecision => &["orders:read", "returns:write"],
            Self::Restock => &["orders:read", "returns:write", "inventory:adjust"],
            Self::Operation => &[],
            Self::ListShipments | Self::Transactions | Self::ListOrders | Self::ShowOrder | Self::ShowDocument => {
                &["orders:read"]
            }
            Self::ShowContact => &["orders:pii", "orders:read"],
            Self::CancelLines => &["orders:cancel"],
            Self::Advance | Self::PrepareShipment | Self::ShipLines => &["shipments:write"],
            Self::InvoiceLines => &["invoices:write"],
            Self::ListInventory | Self::ShowSourceItem | Self::ShowAvailability | Self::ShowMovement => {
                &["inventory:read"]
            }
            Self::CountSourceItem => &["inventory:count"],
            Self::AdjustSourceItem => &["inventory:adjust"],
            Self::StartFeed | Self::ListChanges => &["changes:read"],
            _ => &[],
        }
    }
    fn admin(self) -> bool {
        self == Self::Operation || !self.scopes().is_empty()
    }
    /// Writes what buyers see on the cached pages.
    fn publishes(self) -> bool {
        matches!(
            self,
            Self::Price
                | Self::CreateProduct
                | Self::CreateVariants
                | Self::UpdateProduct
                | Self::SetCategories
                | Self::SetVisibility
                | Self::AddImage
                | Self::ArrangeImages
                | Self::CreateOption
        )
    }
    fn write(self) -> bool {
        self.publishes()
            || matches!(
                self,
                Self::CreateCart
                    | Self::AddCartItem
                    | Self::EditCartItem
                    | Self::SetCoupon
                    | Self::SetAddresses
                    | Self::SelectDelivery
                    | Self::SelectPayment
                    | Self::PlaceOrder
                    | Self::ReturnDecision
                    | Self::Restock
                    | Self::CancelLines
                    | Self::Advance
                    | Self::PrepareShipment
                    | Self::ShipLines
                    | Self::InvoiceLines
                    | Self::CountSourceItem
                    | Self::AdjustSourceItem
                    | Self::StartFeed
            )
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{code}")]
struct Problem {
    status: u16,
    code: &'static str,
    extra: Value,
}
fn problem(status: u16, code: &'static str) -> laravel::Error {
    Problem {
        status,
        code,
        extra: Value::Null,
    }
    .into()
}
fn missing() -> laravel::Error {
    problem(404, "not_found")
}
fn invalid() -> laravel::Error {
    problem(422, "invalid_input")
}
fn now() -> i64 {
    laravel::now().timestamp().as_second()
}
fn timestamp(epoch: i64) -> Result<String> {
    Ok(laravel::time::Timestamp::from_second(epoch)?.to_string())
}
fn hash(data: &str) -> String {
    hex::encode(Sha256::digest(data.as_bytes()))
}
fn valid_id(data: &str) -> bool {
    !data.is_empty()
        && data.len() <= 96
        && data
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
fn random_id() -> Result<String> {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| problem(503, "entropy_unavailable"))?;
    Ok(hex::encode(bytes))
}
fn parse_id(text: &str, prefix: &str) -> Result<u32> {
    let raw = text.strip_prefix(prefix).ok_or_else(missing)?;
    let number = raw.parse::<u32>().map_err(|_| missing())?;
    if number.to_string() != raw || number > i32::MAX as u32 {
        return Err(missing());
    }
    Ok(number)
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Reply {
    status: u16,
    data: Value,
    location: Option<String>,
    etag: Option<String>,
}
fn ok(data: Value) -> Reply {
    Reply {
        status: 200,
        data,
        location: None,
        etag: None,
    }
}
fn created(data: Value, location: String) -> Reply {
    Reply {
        status: 201,
        location: Some(location),
        ..ok(data)
    }
}
struct Context {
    op: Op,
    channel: u32,
    code: String,
    actor: String,
    scopes: String,
    body: Value,
    query: std::collections::BTreeMap<String, String>,
    params: std::collections::BTreeMap<String, String>,
    etag: Option<String>,
    key: String,
    path: String,
    point: Option<Value>,
}
impl Context {
    fn param(&self, key: &str) -> Result<&str> {
        self.params.get(key).map(String::as_str).ok_or_else(missing)
    }
    fn id(&self, key: &str, prefix: &str) -> Result<u32> {
        parse_id(self.param(key)?, prefix)
    }
    fn can(&self, scope: &str) -> bool {
        self.scopes.split_whitespace().any(|a| a == scope)
    }
    fn direct(&self) -> bool {
        self.q("expand") == Some("direct")
    }
    fn q(&self, name: &str) -> Option<&str> {
        self.query.get(name).map(String::as_str)
    }
    fn limit(&self) -> Result<usize> {
        self.q("limit")
            .unwrap_or("50")
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=100).contains(n))
            .ok_or_else(invalid)
    }
    fn string(&self, name: &str) -> Result<&str> {
        self.body[name].as_str().ok_or_else(invalid)
    }
    fn number(&self, name: &str) -> Result<i64> {
        self.body[name].as_i64().ok_or_else(invalid)
    }
    fn binding(&self) -> String {
        let mut filters = self.query.clone();
        filters.remove("cursor");
        filters.remove("limit");
        if self.op == Op::ListChanges {
            filters.remove("expand");
        }
        hash(&format!(
            "{:?}:{}:{}:{}:{filters:?}",
            if self.op == Op::StartFeed {
                Op::ListChanges
            } else {
                self.op
            },
            self.code,
            self.actor,
            self.scopes
        ))
    }
    fn cursor(&self, position: Value) -> Result<String> {
        laravel::crypt::encrypt_string(&json!([self.binding(), now() + 86400 * 30, position]).to_string())
    }
    fn position(&self) -> Result<Option<Value>> {
        let Some(c) = self.q("cursor") else { return Ok(None) };
        if c.len() > 2048 {
            return Err(invalid());
        }
        let value: Value =
            serde_json::from_str(&laravel::crypt::decrypt_string(c).map_err(|_| invalid())?).map_err(|_| invalid())?;
        if value[0] != self.binding() {
            return Err(problem(400, "invalid_cursor"));
        }
        if value[1].as_i64().unwrap_or_default() <= now() {
            return Err(problem(410, "cursor_expired"));
        }
        Ok(Some(value[2].clone()))
    }
}

pub(crate) async fn handle(mut request: Request, op: Op) -> Result<Response> {
    let request_id = random_id()?;
    let output = execute(&mut request, op).await;
    let mut reply = match output {
        Ok(reply) => reply,
        Err(error) => {
            let (status, code, extra) = if let Some(e) = error.downcast_ref::<Problem>() {
                (e.status, e.code, e.extra.clone())
            } else if error.is::<crate::sales::exceptions::InsufficientInventory>()
                || error.is::<crate::product::type_instance::InsufficientProductInventory>()
            {
                (409, "out_of_stock", Value::Null)
            } else if error.is::<crate::cart_rule::CouponUsageLimitExceeded>() {
                (409, "coupon_limit", Value::Null)
            } else if let Some(refused) = error.downcast_ref::<reservations::Refused>() {
                (409, refused.reason.code(), Value::Null)
            } else if error.is::<crate::product::type_instance::CartRequestRefused>() {
                (409, "item_unavailable", Value::Null)
            } else if error.is::<laravel::validation::InvalidInput>() {
                (422, "invalid_input", Value::Null)
            } else {
                tracing::error!(?op,%request_id, "REST request failed");
                (500, "internal_error", Value::Null)
            };
            let mut value = json!({"status":status,"type":format!("/problems/{code}"),"title":code.replace('_'," "),"code":code,"request_id":request_id});
            if let (Some(dst), Some(src)) = (value.as_object_mut(), extra.as_object()) {
                dst.extend(src.clone())
            }
            if op == Op::Token {
                value = json!({"error":code})
            }
            Reply { status, ..ok(value) }
        }
    };
    let status = StatusCode::from_u16(reply.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut response = (status, Json(reply.data)).into_response();
    let h = response.headers_mut();
    h.insert("cache-control", "private, no-store".parse()?);
    h.insert("x-request-id", request_id.parse()?);
    if status.is_client_error() || status.is_server_error() {
        if op != Op::Token {
            h.insert("content-type", "application/problem+json".parse()?);
        }
        if reply.status == 401 {
            h.insert(
                "www-authenticate",
                if op == Op::Token { "Basic" } else { "Bearer" }.parse()?,
            );
        }
        if reply.status == 503 {
            h.insert("retry-after", "5".parse()?);
        }
    }
    if let Some(location) = reply.location.take() {
        h.insert("location", location.parse()?);
    }
    if let Some(etag) = reply.etag.take() {
        h.insert("etag", etag.parse()?);
    }
    Ok(response)
}

async fn execute(req: &mut Request, op: Op) -> Result<Reply> {
    let config = laravel::config();
    let settings = config.section::<access::Settings>();
    if !settings.enabled
        || (!op.admin() && op != Op::Token && !settings.shop)
        || (op.admin() && op.write() && op != Op::StartFeed && !settings.writes)
    {
        return Err(missing());
    }
    let code = req
        .header("X-Channel")
        .filter(|s| valid_id(s))
        .ok_or_else(|| problem(400, "invalid_channel"))?
        .to_owned();
    let current = core::load().await?;
    let channel = current.channel_by_code(&code).ok_or_else(missing)?.id;
    if !op.admin() && op != Op::Token && current.current_channel_code() != Some(&code) {
        return Err(missing());
    }
    let (actor, scopes) = access::actor(req, channel, op).await?;
    current.set_current_channel(channel);
    let mut query = std::collections::BTreeMap::new();
    for (k, v) in url::form_urlencoded::parse(req.uri().query().unwrap_or("").as_bytes()) {
        if query.insert(k.into_owned(), v.into_owned()).is_some() {
            return Err(invalid());
        }
    }
    let allowed: &[&str] = match op {
        Op::ListProducts => &["sku", "ean", "limit", "cursor"],
        Op::ListOrders => &[
            "cursor",
            "limit",
            "number",
            "status",
            "placed_from",
            "placed_until",
            "origin",
        ],
        Op::ListShipments => &["order_revision", "reference"],
        Op::ListReturns | Op::Transactions | Op::ShowContact => &["order_revision"],
        Op::Operation => &["reference"],
        Op::ListInventory => &["cursor", "limit", "variant_id", "source_id", "vendor_id", "sku"],
        Op::ListChanges
        | Op::ListCategories
        | Op::ListFamilies
        | Op::ListFamilyAttributes
        | Op::ListTaxCategories
        | Op::ListCustomerGroups => &["cursor", "limit"],
        Op::ShowProduct => &["currency", "locale"],
        _ => &[],
    };
    let expanded = matches!(
        op,
        Op::ListOrders
            | Op::ShowOrder
            | Op::ShowContact
            | Op::ListInventory
            | Op::ShowSourceItem
            | Op::ShowDocument
            | Op::ListChanges
            | Op::AdminProduct
    ) && query.get("expand").is_some_and(|s| s == "direct");
    if query
        .keys()
        .any(|k| !allowed.contains(&k.as_str()) && !(expanded && k == "expand"))
    {
        return Err(invalid());
    }
    let params = [
        "order_id",
        "cart_id",
        "item_id",
        "variant_id",
        "product_id",
        "attribute_id",
        "family_id",
        "attempt_id",
        "movement_id",
        "kind",
        "document_id",
    ]
    .into_iter()
    .filter_map(|k| req.route(k).map(|v| (k.to_owned(), v.to_owned())))
    .collect();
    let mut ctx = Context {
        op,
        channel,
        actor,
        scopes,
        code,
        params,
        query,
        path: req.path().to_owned(),
        body: Value::Null,
        point: None,
        key: String::new(),
        etag: req.header("If-Match").map(str::to_owned),
    };
    if op.write() || op == Op::Token {
        req.load_input().await.map_err(|_| problem(400, "invalid_body"))?;
        let limit = if op == Op::AddImage { 12 } else { 1 };
        if req.content().is_some_and(|body| body.len() > limit * 1048576) {
            return Err(problem(413, "payload_too_large"));
        }
    }
    if matches!(op, Op::Token | Op::IssueGuestSession) {
        return access::issue(req, &ctx).await;
    }
    if op.write() {
        ctx.key = req
            .header("Idempotency-Key")
            .filter(|s| (16..=128).contains(&s.len()) && s.bytes().all(|v| v.is_ascii_graphic()))
            .ok_or_else(|| problem(400, "invalid_idempotency_key"))?
            .to_owned();
        if op != Op::StartFeed {
            if req
                .header("Content-Type")
                .unwrap_or("")
                .split(';')
                .next()
                .is_none_or(|v| !v.trim().eq_ignore_ascii_case("application/json"))
            {
                return Err(problem(415, "json_required"));
            }
            ctx.body =
                serde_json::from_slice(req.content().ok_or_else(invalid)?).map_err(|_| problem(400, "invalid_json"))?;
            validation::validate(&ctx)?;
        }
        if op == Op::CountSourceItem && ctx.etag.is_none() {
            return Err(problem(428, "if_match_required"));
        }
    }
    if matches!(op, Op::SelectDelivery | Op::PlaceOrder) {
        ctx.point = shop::verify_pickup(&ctx).await?;
    }
    let mut admission = reservations::Admission::default();
    let reply = loop {
        let reply = db::transaction(async |_| {
            if op.write() {
                commands::perform(&ctx).await
            } else {
                dispatch(&ctx).await
            }
        })
        .await;
        if op != Op::PlaceOrder || !admission.again(&reply).await? {
            break reply?;
        }
    };
    if op.publishes() || matches!(op, Op::Restock | Op::CountSourceItem | Op::AdjustSourceItem) {
        crate::fpc::clear().await?;
    }
    if op == Op::PlaceOrder {
        shop::start_attempt(&ctx, &reply.data).await?;
    }
    Ok(reply)
}

async fn dispatch(ctx: &Context) -> Result<Reply> {
    match ctx.op {
        Op::ListProducts | Op::AdminProduct => catalog::read(ctx).await,
        Op::ListCategories
        | Op::ListFamilies
        | Op::ListFamilyAttributes
        | Op::ListTaxCategories
        | Op::ListCustomerGroups => dictionaries::read(ctx).await,
        op if op.publishes() => {
            // Keep the repository and storage futures out of the shared router's Send bound.
            let update: std::pin::Pin<Box<dyn Future<Output = Result<Reply>> + Send + '_>> = match op {
                Op::Price => Box::pin(catalog::write(ctx)),
                Op::AddImage | Op::ArrangeImages => Box::pin(images::write(ctx)),
                Op::CreateOption => Box::pin(dictionaries::create_option(ctx)),
                _ => Box::pin(products::write(ctx)),
            };
            update.await
        }
        Op::Operation => commands::lookup(ctx).await,
        Op::ListReturns
        | Op::ListShipments
        | Op::Transactions
        | Op::ListOrders
        | Op::ShowOrder
        | Op::ShowContact
        | Op::ShowCustomerOrder
        | Op::ShowDocument => orders::read(ctx).await,
        Op::ReturnDecision
        | Op::Restock
        | Op::Advance
        | Op::PrepareShipment
        | Op::CancelLines
        | Op::ShipLines
        | Op::InvoiceLines => orders::write(ctx).await,
        Op::Reservations | Op::ListInventory | Op::ShowSourceItem | Op::ShowAvailability | Op::ShowMovement => {
            inventory::read(ctx).await
        }
        Op::CountSourceItem | Op::AdjustSourceItem => inventory::write(ctx).await,
        Op::ListChanges | Op::StartFeed => changes::handle(ctx).await,
        _ => shop::handle(ctx).await,
    }
}
