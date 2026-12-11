//! `Customer\CustomerGroupTableSeeder`: the guest, general, and wholesale customer groups.

use laravel::db::{self, values};

use super::{InstallParameters, sync_sequences, trans};

const GROUPS: [(i32, &str); 3] = [(1, "guest"), (2, "general"), (3, "wholesale")];

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("customer_groups").delete().await?;

    let groups: Vec<_> = GROUPS
        .iter()
        .map(|&(id, code)| {
            values! {
                id: id,
                code: code,
                name: trans(&format!("customer.customer-groups.{code}"), &params.default_locale),
                is_user_defined: false,
            }
        })
        .collect();

    db::table("customer_groups").insert(groups).await?;

    sync_sequences(&["customer_groups"]).await
}
