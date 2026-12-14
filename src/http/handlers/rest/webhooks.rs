use super::*;
use laravel::http::client::{Client, reqwest};
use ring::hmac;

/// Deliver committed change notifications to the operator-configured channel subscriber.
#[laravel::console::command("rest:deliver")]
async fn deliver(#[arg(long)] retry: Option<i64>) -> Result<()> {
    let config = laravel::config();
    let settings = config.section::<access::Settings>();
    if !settings.enabled || settings.webhook_url.is_empty() {
        return Ok(());
    }
    let url = url::Url::parse(&settings.webhook_url)?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || settings.webhook_secret.len() < 32
    {
        return Err(laravel::Error::msg(
            "Expected HTTPS webhook URL and at least 32 bytes of signing key",
        ));
    }
    let since = settings.webhook_from.parse::<laravel::time::Timestamp>()?;
    let channel = &settings.webhook_channel;
    let ch = core::load()
        .await?
        .channel_by_code(channel)
        .ok_or_else(|| laravel::Error::msg("Unknown webhook channel"))?
        .id;
    if let Some(id) = retry {
        let changed=db::query!("UPDATE rr_api_changes SET attempts=0,next_attempt_at=now() WHERE id={id} AND channel_id={ch} AND attempts>=10 AND delivered_at IS NULL AND next_attempt_at<=now() AND occurred_at>={since}").update().await?;
        if changed == 0 {
            return Err(laravel::Error::msg("No exhausted delivery for this event"));
        }
    }
    let http = Client::new()
        .timeout(4.seconds())
        .configure_transport(|t| t.redirect(reqwest::redirect::Policy::none()));
    let key = hmac::Key::new(hmac::HMAC_SHA256, settings.webhook_secret.as_bytes());
    // A short lease, never a transaction covering a network operation.
    let start = std::time::Instant::now();
    for _ in 0..100 {
        if start.elapsed().as_secs() >= 45 {
            break;
        }
        let Some(row) = db::query!(
            "WITH next AS (
 SELECT id FROM rr_api_changes WHERE channel_id={ch} AND occurred_at>={since} AND delivered_at IS NULL
 AND attempts<10 AND next_attempt_at<=now() ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED)
 UPDATE rr_api_changes a SET attempts=a.attempts+1,next_attempt_at=now()+interval '60 seconds'
 FROM next WHERE a.id=next.id RETURNING a.*"
        )
        .select_one()
        .await?
        else {
            break;
        };
        let id: i64 = row.try_get("id")?;
        let attempts: i32 = row.try_get("attempts")?;
        let body = changes::event(&row, channel)?.to_string();
        let time = now().to_string();
        let tag = hmac::sign(&key, format!("{time}.{body}").as_bytes());
        let response = http
            .post(url.as_str())
            .header("X-RR-Timestamp", time)
            .header("X-RR-Signature", format!("v1={}", hex::encode(tag.as_ref())))
            .body(body, "application/json")
            .await;
        let sent = response.is_ok_and(|r| r.successful());
        let delay = (30_i64 << attempts).min(3600);
        db::query!(
            "UPDATE rr_api_changes SET delivered_at=CASE WHEN {sent} THEN now() END,
 next_attempt_at=now()+{delay}*interval '1 second' WHERE id={id} AND attempts={attempts} AND delivered_at IS NULL"
        )
        .statement()
        .await?;
        if !sent && attempts == 10 {
            tracing::error!(event_id = id, "REST webhook retries exhausted")
        }
    }
    Ok(())
}

#[laravel::console::command("rest:prune")]
async fn prune() -> Result<()> {
    db::query!("DELETE FROM rr_api_tokens WHERE expires_at<now()")
        .statement()
        .await?;
    db::query!("DELETE FROM rr_api_commands WHERE created_at<now()-interval '48 hours'")
        .statement()
        .await?;
    Ok(())
}
