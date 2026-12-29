use soroban_sdk::{contractevent, Address, Symbol};

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LotCreated {
    #[topic]
    pub lot_id: u64,
    #[topic]
    pub buyer: Address,
    pub crop: Symbol,
    pub price_per_kg: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeliveryRecorded {
    #[topic]
    pub lot_id: u64,
    #[topic]
    pub farmer: Address,
    pub kg: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FarmerPaid {
    #[topic]
    pub lot_id: u64,
    #[topic]
    pub farmer: Address,
    pub gross: i128,
    pub levy: i128,
    pub repaid: i128,
    pub paid: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LotPaid {
    #[topic]
    pub lot_id: u64,
    pub buyer: Address,
    pub total: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LotSettled {
    #[topic]
    pub lot_id: u64,
    pub levy_total: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LotCancelled {
    #[topic]
    pub lot_id: u64,
}

/// A transfer to `account` failed (for example, no trustline), so the money is held for it.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PayoutHeld {
    #[topic]
    pub lot_id: u64,
    #[topic]
    pub account: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PayoutClaimed {
    #[topic]
    pub account: Address,
    pub amount: i128,
}

/// The operator replaced a recorded weight. Zero means the delivery was removed.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeliveryCorrected {
    #[topic]
    pub lot_id: u64,
    #[topic]
    pub farmer: Address,
    pub old_kg: i128,
    pub new_kg: i128,
}

/// The farmer signed for the weight they say they delivered. It disagrees with the co-op when
/// `kg` is not `recorded_kg`.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeliverySigned {
    #[topic]
    pub lot_id: u64,
    #[topic]
    pub farmer: Address,
    pub kg: i128,
    pub recorded_kg: i128,
}
