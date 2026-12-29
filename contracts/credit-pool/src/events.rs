use soroban_sdk::{contractevent, Address};

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Deposited {
    #[topic]
    pub funder: Address,
    pub amount: i128,
    pub shares: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Withdrawn {
    #[topic]
    pub funder: Address,
    pub amount: i128,
    pub shares: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Disbursed {
    #[topic]
    pub dealer: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Repaid {
    pub principal: i128,
    pub interest: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LossRecorded {
    pub principal: i128,
}

/// A funder joined the withdrawal queue. The shares are locked until paid or cancelled.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalQueued {
    #[topic]
    pub id: u64,
    #[topic]
    pub funder: Address,
    pub shares: i128,
}

/// A queued withdrawal was paid, fully when `shares_left` is 0.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalFilled {
    #[topic]
    pub id: u64,
    #[topic]
    pub funder: Address,
    pub amount: i128,
    pub shares: i128,
    pub shares_left: i128,
}

/// A queued withdrawal ended without being paid in full and its shares went back to the funder:
/// they cancelled it, or the token refused to pay them.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalReturned {
    #[topic]
    pub id: u64,
    #[topic]
    pub funder: Address,
    pub shares: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReserveAdded {
    #[topic]
    pub from: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReserveRemoved {
    #[topic]
    pub to: Address,
    pub amount: i128,
}

/// The co-op's reserve paid for part or all of a loss. Follows `LossRecorded`.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReserveUsed {
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MinReserveChanged {
    pub bps: u32,
}
