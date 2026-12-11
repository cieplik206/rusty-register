//! Port of `packages/Webkul/RMA/src/Repositories`: `rusty-register-rma`'s rules with the store's
//! configuration read for them, and the custom fields a request carries.

use laravel::model::create;
use rusty_register_rma::repository::ReopenSettings;
pub use rusty_register_rma::repository::{can_cancel_rma, can_close_rma, item, reasons_by_resolution_type};
use serde_json::{Map, Value};

use crate::models::rma::{RMA, RMAAdditionalField};
use crate::product::data::to_number;
use crate::support::core::{self, config::display};

/// `canReopenRma($rma)`: a canceled or declined request, while the store takes new requests for
/// such.
pub async fn can_reopen_rma(rma: &RMA) -> laravel::Result<bool> {
    let core = core::load().await?;
    let allowed = |key: &str| display(&core.config_data(&format!("sales.rma.setting.{key}"))) == "yes";

    Ok(rusty_register_rma::repository::can_reopen_rma(
        rma,
        ReopenSettings {
            cancelled_requests: allowed("allowed_new_rma_request_for_cancelled_request"),
            declined_requests: allowed("allowed_new_rma_request_for_declined_request"),
        },
    ))
}

/// `isRmaExpired($rma)`: the return period of the ordered item ran out, or, for an item without
/// one, the store's default number of days since the request.
pub async fn is_rma_expired(rma: &RMA) -> laravel::Result<bool> {
    rusty_register_rma::repository::is_rma_expired(rma, async || {
        let core = core::load().await?;

        Ok(to_number(&core.config_data("sales.rma.setting.default_allow_days")).map_or(0, |days| days.trunc() as i64))
    })
    .await
}

/// `RMAAdditionalFieldRepository::createManyForRma($rmaId, $customAttributes)`: a row per custom
/// field, a list of values joined with commas.
pub async fn create_additional_fields(rma_id: u32, custom_attributes: &Map<String, Value>) -> laravel::Result<()> {
    for (key, value) in custom_attributes {
        let value = match value {
            Value::Array(values) => values.iter().map(display).collect::<Vec<_>>().join(","),
            Value::Object(values) => values.values().map(display).collect::<Vec<_>>().join(","),
            Value::Null => String::new(),
            other => display(other),
        };

        create!(RMAAdditionalField {
            rma_id: Some(rma_id),
            rma_custom_field_id: key.parse::<u32>().ok(),
            value: Some(value),
        })
        .await?;
    }

    Ok(())
}
