use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use subtle::ConstantTimeEq;

pub(super) const SCOPES: &[&str] = &[
    "products:read",
    "products:write",
    "media:write",
    "prices:write",
    "returns:write",
    "orders:read",
    "orders:pii",
    "orders:cancel",
    "shipments:write",
    "invoices:write",
    "inventory:read",
    "inventory:count",
    "inventory:adjust",
    "changes:read",
];

#[derive(laravel::config::Section)]
pub(crate) struct Settings {
    #[env("RR_API_ENABLED", default = false)]
    pub enabled: bool,
    #[env("RR_API_WRITES", default = false)]
    pub writes: bool,
    #[env("RR_API_SHOP", default = false)]
    pub shop: bool,
    #[env("RR_API_WEBHOOK_CHANNEL", default = "")]
    pub webhook_channel: String,
    #[env("RR_API_WEBHOOK_URL", default = "")]
    pub webhook_url: String,
    #[env("RR_API_WEBHOOK_SECRET", default = "")]
    pub webhook_secret: String,
    #[env("RR_API_WEBHOOK_FROM", default = "")]
    pub webhook_from: String,
}

pub(super) async fn actor(req: &Request, channel: u32, op: Op) -> Result<(String, String)> {
    if matches!(op, Op::ShowProduct | Op::IssueGuestSession | Op::Token) {
        return Ok((String::new(), String::new()));
    }
    let digest = hash(req.bearer_token().ok_or_else(|| problem(401, "unauthenticated"))?);
    let Some(row) = db::query!(
        "SELECT t.subject,t.scopes,t.client,t.channel_id
        FROM rr_api_tokens t LEFT JOIN rr_api_clients c ON t.client=c.name
        WHERE t.digest={digest} AND t.expires_at>now() AND
        (t.client IS NULL OR (c.channel_id=t.channel_id AND c.expires_at>now() AND c.scopes=t.scopes))"
    )
    .select_one()
    .await?
    else {
        return Err(problem(401, "unauthenticated"));
    };
    let scopes: String = row.try_get("scopes")?;
    let admin = row.try_get::<Option<String>>("client")?.is_some();
    if row.try_get::<i64>("channel_id")? != i64::from(channel)
        || admin != op.admin()
        || !op
            .scopes()
            .iter()
            .all(|scope| scopes.split_whitespace().any(|a| a == *scope))
    {
        return Err(problem(403, "forbidden"));
    }
    Ok((row.try_get("subject")?, scopes))
}

pub(super) async fn issue(req: &Request, ctx: &Context) -> Result<Reply> {
    let ch = ctx.channel;
    let (client, subject, scopes, lifetime) = if ctx.op == Op::Token {
        let invalid = || problem(401, "invalid_client");
        let basic = STANDARD
            .decode(
                req.header("Authorization")
                    .and_then(|s| s.strip_prefix("Basic "))
                    .ok_or_else(invalid)?,
            )
            .map_err(|_| invalid())?;
        let (name, secret) = std::str::from_utf8(&basic)
            .ok()
            .and_then(|s| s.split_once(':'))
            .ok_or_else(invalid)?;
        if !req
            .header("Content-Type")
            .and_then(|v| v.split(';').next())
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/x-www-form-urlencoded"))
        {
            return Err(problem(400, "invalid_request"));
        }
        let form = url::form_urlencoded::parse(req.content().ok_or_else(invalid)?).collect::<Vec<_>>();
        if form.len() != 1 || form[0].0 != "grant_type" || form[0].1 != "client_credentials" {
            return Err(problem(400, "unsupported_grant_type"));
        }
        let row = db::query!(
            "SELECT secret_hash,scopes FROM rr_api_clients WHERE name={name} AND channel_id={ch} AND expires_at>now()"
        )
        .select_one()
        .await?
        .ok_or_else(invalid)?;
        let expected: String = row.try_get("secret_hash")?;
        if !bool::from(hash(secret).as_bytes().ct_eq(expected.as_bytes())) {
            return Err(invalid());
        }
        (
            Some(name.to_owned()),
            format!("client:{name}"),
            row.try_get::<String>("scopes")?,
            3600i64,
        )
    } else {
        (None, format!("guest_{}", random_id()?), String::new(), 86400i64)
    };
    let token = random_id()?;
    let digest = hash(&token);
    let until = now() + lifetime;
    db::query!("INSERT INTO rr_api_tokens(digest,subject,channel_id,client,scopes,expires_at) VALUES({digest},{subject},{ch},{client},{scopes},to_timestamp({until}))").statement().await?;
    Ok(ok(if client.is_some() {
        json!({"access_token":token,"token_type":"Bearer","expires_in":lifetime,"scope":scopes})
    } else {
        json!({"access_token":token,"subject_id":subject,"expires_at":timestamp(until)?})
    }))
}

/// Install or rotate a channel-scoped OAuth client without sending its plaintext secret to the console.
#[laravel::console::command("rest:client")]
async fn client(
    #[arg(long)] name: String,
    #[arg(long)] channel: String,
    #[arg(long)] sha256: Option<String>,
    #[arg(long, default_value = "orders:read,inventory:read")] scopes: String,
    #[arg(long, default_value = "30")] days: i64,
    #[arg(long)] revoke: bool,
    console: &mut laravel::console::Console,
) -> Result<()> {
    if !valid_id(&name) {
        return Err(laravel::Error::msg("Invalid client name"));
    }
    let ch = core::load()
        .await?
        .channel_by_code(&channel)
        .ok_or_else(|| laravel::Error::msg("Unknown channel"))?
        .id;
    let scopes = scopes.split(',').map(str::trim).collect::<Vec<_>>();
    if scopes.iter().any(|s| !SCOPES.contains(s)) || !(1..=365).contains(&days) {
        return Err(laravel::Error::msg("Invalid scopes or lifetime"));
    }
    let scopes = scopes.join(" ");
    let digest = sha256.unwrap_or_default().to_ascii_lowercase();
    if !revoke && (digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err(laravel::Error::msg(
            "Provide the SHA-256 digest of a random client secret",
        ));
    }
    db::transaction(async |_|{
        db::query!("DELETE FROM rr_api_clients WHERE name={name} AND channel_id={ch}").statement().await?;
        if !revoke {
            let until=now()+days*86400;
            db::query!("INSERT INTO rr_api_clients(name,channel_id,secret_hash,scopes,expires_at) VALUES({name},{ch},{digest},{scopes},to_timestamp({until}))").statement().await?;
        }
        Ok(())
    }).await?;
    console.success(if revoke { "Client revoked" } else { "Client registered" });
    Ok(())
}
