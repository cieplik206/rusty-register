//! `StatesTableSeeder`: every country state from Bagisto's `states.json`.

use laravel::db::{self, values};
use serde::Deserialize;

use crate::seeders::installer::sync_sequences;

#[derive(Deserialize)]
struct State {
    id: i32,
    country_code: String,
    code: String,
    default_name: String,
    country_id: i32,
}

pub async fn seed() -> laravel::Result<()> {
    db::table("country_states").delete().await?;

    let states: Vec<State> = serde_json::from_str(include_str!("../data/states.json"))?;

    let rows: Vec<_> = states
        .iter()
        .map(|state| {
            values! {
                id: state.id,
                country_code: &state.country_code,
                code: &state.code,
                default_name: &state.default_name,
                country_id: state.country_id,
            }
        })
        .collect();

    db::table("country_states").insert(rows).await?;

    // Bagisto leaves this sequence behind; advancing it lets new states be added on PostgreSQL...
    sync_sequences(&["country_states"]).await
}
