use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum SettlementError {
    InvalidAmount = 1,
    LotNotFound = 2,
    LotNotOpen = 3,
    LotEmpty = 4,
    TooManyDeliveries = 5,
    LevyTooHigh = 6,
    LotNotPaid = 7,
    /// The lot's total is not what the buyer agreed to pay.
    TotalMismatch = 8,
    NothingToClaim = 9,
    /// No delivery is recorded for this farmer in this lot.
    NoDelivery = 10,
}
