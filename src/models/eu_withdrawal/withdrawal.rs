//! Port of `packages/Webkul/EUWithdrawal/src/Models/Withdrawal.php`.

use laravel::model::{BelongsTo, Changes, Hooks, model};
use laravel::time::Timestamp;

use crate::models::sales::Order;

#[model(table = "eu_withdrawals", hooks)]
pub struct Withdrawal {
    pub id: u64,
    pub uuid: String,
    pub order_id: u32,
    pub customer_id: Option<u32>,
    #[default]
    pub is_guest: bool,
    pub customer_email: String,
    pub channel_id: u32,
    pub locale: String,
    pub reason_text: Option<String>,
    pub received_at: Timestamp,
    pub confirmation_sent_at: Option<Timestamp>,
    pub final_confirmation_sent_at: Option<Timestamp>,
    pub confirmation_error: Option<String>,
    #[default]
    pub status: String,
    pub declined_at: Option<Timestamp>,
    pub declined_reason: Option<String>,
    pub declined_by_user_id: Option<u32>,
    pub refunded_at: Option<Timestamp>,
    pub refunded_by_user_id: Option<u32>,
    pub refund_note: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub order: BelongsTo<Order>,
}

/// Port of `Webkul\EUWithdrawal\Enums\WithdrawalStatus`: the states a withdrawal request moves
/// through.
impl Withdrawal {
    /// `WithdrawalStatus::RECEIVED`: the declaration is recorded and awaits the admin.
    pub const STATUS_RECEIVED: &str = "received";
    /// `WithdrawalStatus::REFUNDED`: the refund was issued.
    pub const STATUS_REFUNDED: &str = "refunded";
    /// `WithdrawalStatus::DECLINED`: the merchant contests the entitlement.
    pub const STATUS_DECLINED: &str = "declined";
}

/// Port of `packages/Webkul/EUWithdrawal/src/Observers/WithdrawalObserver.php`: the declaration's
/// evidence never changes after insert, and its record is never deleted.
impl Hooks for Withdrawal {
    /// `updating()`: rejects any update that touches an evidence column (`EVIDENCE_COLUMNS`).
    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        let evidence = [
            ("uuid", changes.has(Withdrawal::uuid)),
            ("order_id", changes.has(Withdrawal::order_id)),
            ("customer_id", changes.has(Withdrawal::customer_id)),
            ("is_guest", changes.has(Withdrawal::is_guest)),
            ("customer_email", changes.has(Withdrawal::customer_email)),
            ("channel_id", changes.has(Withdrawal::channel_id)),
            ("locale", changes.has(Withdrawal::locale)),
            ("reason_text", changes.has(Withdrawal::reason_text)),
            ("received_at", changes.has(Withdrawal::received_at)),
        ];

        match evidence.into_iter().find(|(_, changed)| *changed) {
            Some((column, _)) => Err(laravel::Error::msg(format!(
                "Withdrawal evidence column '{column}' is immutable after insert."
            ))),
            None => Ok(()),
        }
    }

    /// `deleting()`: rejects any attempt to delete a withdrawal.
    async fn deleting(&self) -> laravel::Result<()> {
        Err(laravel::Error::msg(
            "Withdrawal records are append-only and cannot be deleted via Eloquent. \
             Use the eu-withdrawal:purge command for retention-based anonymisation.",
        ))
    }
}
