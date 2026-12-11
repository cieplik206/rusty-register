//! Port of `Webkul\Admin\Http\Controllers\CommandPaletteController`.

use laravel::cache;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::admin::command_palette;
use crate::support::core;

/// `CACHE_TTL`: how long a built index is trusted for, in seconds.
const CACHE_TTL: i64 = 900;

/// `admin.command_palette.index`: everything the signed in admin may reach, cached per role and
/// locale, with the record sources the palette searches live.
pub async fn index() -> laravel::Result<Json<Value>> {
    let admin = core::current().admin();
    let admin = admin.as_deref();

    let data: Vec<Value> = cache::remember(&command_palette::cache_key(admin), CACHE_TTL.seconds(), || async {
        command_palette::items(admin)
    })
    .await?;

    Ok(Json(json!({
        "data": data,
        "sources": command_palette::record_sources(admin),
    })))
}
