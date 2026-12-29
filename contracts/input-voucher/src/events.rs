use soroban_sdk::{contractevent, Address, BytesN};

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DealerApproved {
    #[topic]
    pub dealer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DealerRevoked {
    #[topic]
    pub dealer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CreditOpened {
    #[topic]
    pub farmer: Address,
    pub limit: i128,
    pub interest_bps: u32,
    pub expires_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Redeemed {
    #[topic]
    pub farmer: Address,
    #[topic]
    pub dealer: Address,
    pub amount: i128,
    pub fee: i128,
    pub invoice: BytesN<32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepaymentApplied {
    #[topic]
    pub farmer: Address,
    pub principal: i128,
    pub interest: i128,
}

/// A direct repayment from a wallet, before harvest. Followed by `RepaymentApplied`.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectRepayment {
    #[topic]
    pub farmer: Address,
    #[topic]
    pub payer: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WrittenOff {
    #[topic]
    pub farmer: Address,
    pub principal: i128,
    pub interest: i128,
}

/// The admin asked for a dealer. It cannot be paid until the guardian confirms.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DealerProposed {
    #[topic]
    pub dealer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuardianProposed {
    #[topic]
    pub guardian: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuardianChanged {
    #[topic]
    pub guardian: Address,
}

/// Looser caps wait for the guardian.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LimitsProposed {
    pub max_line: i128,
    pub max_dealer_window: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LimitsChanged {
    pub max_line: i128,
    pub max_dealer_window: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DueExtended {
    #[topic]
    pub farmer: Address,
    pub due_at: u64,
}

/// A debt was cleared after its due date.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepaidLate {
    #[topic]
    pub farmer: Address,
    pub due_at: u64,
}
