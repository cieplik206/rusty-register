//! `CountriesTableSeeder`: every country from Bagisto's `countries.json`.

use laravel::db::{self, values};
use serde::Deserialize;

use crate::seeders::installer::sync_sequences;

#[derive(Deserialize)]
struct Country {
    id: i32,
    code: String,
    name: String,
}

pub async fn seed() -> laravel::Result<()> {
    db::table("countries").delete().await?;

    let countries: Vec<Country> = serde_json::from_str(include_str!("../data/countries.json"))?;

    let rows: Vec<_> = countries
        .iter()
        .map(|country| {
            values! {
                id: country.id,
                code: &country.code,
                name: &country.name,
            }
        })
        .collect();

    db::table("countries").insert(rows).await?;

    // Bagisto leaves this sequence behind; advancing it lets new countries be added on PostgreSQL...
    sync_sequences(&["countries"]).await
}
