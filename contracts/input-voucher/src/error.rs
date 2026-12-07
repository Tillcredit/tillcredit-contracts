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
}
