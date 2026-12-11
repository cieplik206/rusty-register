//! `AttributeFamilyTableSeeder`: the default attribute family.

use laravel::db::{self, values};

use crate::seeders::installer::{InstallParameters, sync_sequences, trans};

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("attribute_families").delete().await?;

    db::table("attribute_families")
        .insert(values! {
            id: 1,
            code: "default",
            name: trans("attribute.attribute-families.default", &params.default_locale),
            status: false,
            is_user_defined: true,
        })
        .await?;

    sync_sequences(&["attribute_families"]).await
}
