use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum VoucherError {
    SettlementAlreadySet = 1,
    SettlementNotSet = 2,
    InvalidAmount = 3,
    DealerNotApproved = 4,
    NoCreditLine = 5,
    CreditExpired = 6,
    LimitExceeded = 7,
    OutstandingDebt = 8,
    RepaymentExceedsDebt = 9,
    RateTooHigh = 10,
    InvalidExpiry = 11,
    /// The line is larger than the cap for one farmer.
    LineTooLarge = 12,
    /// The dealer has received the most allowed in one 30-day window.
    DealerCapReached = 13,
    /// Nothing is waiting for the guardian to confirm.
    NothingToConfirm = 14,
    /// The debt is not due yet, so it cannot be written off.
    NotDueYet = 15,
    /// A due date can only move later.
    InvalidDueDate = 16,
}
