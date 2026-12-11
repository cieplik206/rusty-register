//! Port of `packages/Webkul/RMA/src/Enums`.

/// Port of `Webkul\RMA\Enums\DefaultRMAStatusEnum`: the ids of the return statuses the package
/// seeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum DefaultRmaStatus {
    Pending = 1,
    Accept = 2,
    Awaiting = 3,
    DispatchedPackage = 4,
    ReceivedPackage = 5,
    Solved = 6,
    Declined = 7,
    ItemCanceled = 8,
    Canceled = 9,
}

impl DefaultRmaStatus {
    /// The status's id (`->value`).
    pub fn value(self) -> u32 {
        self as u32
    }
}
