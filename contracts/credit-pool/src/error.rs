use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum PoolError {
    VoucherAlreadySet = 1,
    VoucherNotSet = 2,
    InvalidAmount = 3,
    InsufficientShares = 4,
    InsufficientLiquidity = 5,
    ZeroShares = 6,
    ExceedsOutstanding = 7,
    /// The voucher reported a repayment whose tokens are not in the pool.
    RepaymentNotReceived = 8,
    /// Every asset was written off while shares still exist; new deposits would be diluted.
    PoolDepleted = 9,
    /// The shares are worth nothing, so there is nothing to queue for.
    NothingToWithdraw = 10,
    /// No waiting withdrawal has this id: it was paid, cancelled or never existed.
    TicketNotFound = 11,
    /// The co-op's reserve is too small for this much lending.
    ReserveTooSmall = 12,
    /// The reserve and its minimum can only go down while nothing is lent out.
    MoneyIsLentOut = 13,
}
