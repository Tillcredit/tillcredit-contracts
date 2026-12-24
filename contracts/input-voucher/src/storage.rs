use soroban_sdk::{contracttype, Address, Env};

pub const INSTANCE_BUMP_THRESHOLD: u32 = 120_960;
pub const INSTANCE_BUMP_TO: u32 = 518_400;
pub const PERSISTENT_BUMP_THRESHOLD: u32 = 120_960;
pub const PERSISTENT_BUMP_TO: u32 = 1_036_800;

/// A farmer's credit line for one season.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CreditLine {
    /// Most the farmer may redeem in total this season.
    pub limit: i128,
    /// Total redeemed so far this season.
    pub drawn: i128,
    /// Unpaid principal.
    pub principal: i128,
    /// Unpaid interest.
    pub interest: i128,
    /// Flat fee in basis points charged on each redemption.
    pub interest_bps: u32,
    /// Unix seconds after which redemptions stop.
    pub expires_at: u64,
}

/// A farmer's lifetime credit history across every season. Any lender on Stellar can read it.
#[contracttype]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CreditRecord {
    /// Season lines opened.
    pub lines_opened: u32,
    /// Times the farmer's debt was brought back to zero by repayment.
    pub debts_cleared: u32,
    /// Lines written off by the cooperative.
    pub defaults: u32,
    /// Total principal ever drawn.
    pub borrowed: i128,
    /// Total ever repaid, principal and interest.
    pub repaid: i128,
    /// Total principal ever written off.
    pub written_off: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum VoucherKey {
    Pool,
    Settlement,
    Dealer(Address),
    Credit(Address),
    Record(Address),
}

pub fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_BUMP_THRESHOLD, INSTANCE_BUMP_TO);
}

pub fn pool(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&VoucherKey::Pool)
        .expect("pool set in constructor")
}

pub fn is_dealer(env: &Env, dealer: &Address) -> bool {
    let key = VoucherKey::Dealer(dealer.clone());
    let p = env.storage().persistent();
    if p.has(&key) {
        p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
        true
    } else {
        false
    }
}

pub fn set_dealer(env: &Env, dealer: &Address, approved: bool) {
    let key = VoucherKey::Dealer(dealer.clone());
    let p = env.storage().persistent();
    if approved {
        p.set(&key, &true);
        p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
    } else {
        p.remove(&key);
    }
}

pub fn credit(env: &Env, farmer: &Address) -> Option<CreditLine> {
    let key = VoucherKey::Credit(farmer.clone());
    let p = env.storage().persistent();
    let line = p.get::<_, CreditLine>(&key);
    if line.is_some() {
        p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
    }
    line
}

pub fn set_credit(env: &Env, farmer: &Address, line: &CreditLine) {
    let key = VoucherKey::Credit(farmer.clone());
    let p = env.storage().persistent();
    p.set(&key, line);
    p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
}

pub fn record(env: &Env, farmer: &Address) -> CreditRecord {
    let key = VoucherKey::Record(farmer.clone());
    let p = env.storage().persistent();
    match p.get::<_, CreditRecord>(&key) {
        Some(r) => {
            p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
            r
        }
        None => CreditRecord::default(),
    }
}

pub fn set_record(env: &Env, farmer: &Address, record: &CreditRecord) {
    let key = VoucherKey::Record(farmer.clone());
    let p = env.storage().persistent();
    p.set(&key, record);
    p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
}
