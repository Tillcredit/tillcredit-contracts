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
}
