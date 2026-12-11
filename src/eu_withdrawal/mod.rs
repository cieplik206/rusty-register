//! Bagisto's `Webkul\EUWithdrawal` package: the statutory withdrawal from a distance contract.

pub mod service;

/// Port of `Webkul\EUWithdrawal\Enums\WithdrawalStatus`: the `status` of a withdrawal record.
pub struct WithdrawalStatus;

impl WithdrawalStatus {
    pub const RECEIVED: &str = "received";
    pub const REFUNDED: &str = "refunded";
    pub const DECLINED: &str = "declined";
}
