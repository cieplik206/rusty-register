//! Purpose-specific consent history for an opaque subject in a single channel.
//! The application owns the identity, the text/version of each notice, and authorization.
use laravel::db;
use laravel::model::{create, model};
use laravel::time::Timestamp;

#[model(table = "consent_preferences")]
struct Preference {
    pub id: u32,
    pub channel_id: u32,
    pub subject: String,
    pub purpose: String,
}

#[model(table = "consent_decisions")]
pub struct Decision {
    pub id: u32,
    pub preference_id: u32,
    pub version: String,
    pub granted: bool,
    pub decided_at: Timestamp,
}

fn valid(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 255
}
async fn latest(id: u32) -> laravel::Result<Option<Decision>> {
    Decision::query()
        .filter(Decision::preference_id.eq(id))
        .order_by(Decision::id.desc())
        .first()
        .await
}

pub async fn record(
    channel_id: u32,
    subject: &str,
    purpose: &str,
    version: &str,
    granted: bool,
) -> laravel::Result<Decision> {
    if ![subject, purpose, version].into_iter().all(valid) {
        return Err(laravel::abort(422));
    }
    db::transaction(async |_| {
        db::table("consent_preferences")
            .insert_or_ignore(
                db::Values::new()
                    .set("channel_id", channel_id)
                    .set("subject", subject)
                    .set("purpose", purpose),
            )
            .await?;
        let pref = Preference::query()
            .filter(
                Preference::channel_id.eq(channel_id)
                    & Preference::subject.eq(subject)
                    & Preference::purpose.eq(purpose),
            )
            .lock_for_update()
            .first()
            .await?
            .ok_or_else(|| laravel::abort(404))?;
        if let Some(old) = latest(pref.id).await?
            && old.granted == granted
            && old.version == version
        {
            return Ok(old);
        }
        create!(Decision {
            preference_id: pref.id,
            version: version,
            granted: granted,
            decided_at: laravel::now()
        })
        .await
    })
    .await
}

pub async fn current(channel_id: u32, subject: &str, purpose: &str) -> laravel::Result<Option<Decision>> {
    let pref = Preference::query()
        .filter(
            Preference::channel_id.eq(channel_id) & Preference::subject.eq(subject) & Preference::purpose.eq(purpose),
        )
        .first()
        .await?;
    match pref {
        Some(p) => latest(p.id).await,
        None => Ok(None),
    }
}

pub async fn history(channel_id: u32, subject: &str, purpose: &str) -> laravel::Result<Vec<Decision>> {
    let Some(pref) = Preference::query()
        .filter(
            Preference::channel_id.eq(channel_id) & Preference::subject.eq(subject) & Preference::purpose.eq(purpose),
        )
        .first()
        .await?
    else {
        return Ok(Vec::new());
    };
    Decision::query()
        .filter(Decision::preference_id.eq(pref.id))
        .order_by(Decision::id)
        .get()
        .await
}
