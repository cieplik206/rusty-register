//! `RolesTableSeeder`: the administrator role with every permission.

use laravel::db::{self, values};

use crate::seeders::installer::{InstallParameters, sync_sequences, trans};

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("admins").delete().await?;
    db::table("roles").delete().await?;

    db::table("roles")
        .insert(values! {
            id: 1,
            name: trans("user.roles.name", &params.default_locale),
            description: trans("user.roles.description", &params.default_locale),
            permission_type: "all",
        })
        .await?;

    sync_sequences(&["roles"]).await
}
