use soroban_sdk::{contracttype, Address, Env, Symbol, Vec};

pub const INSTANCE_BUMP_THRESHOLD: u32 = 120_960;
pub const INSTANCE_BUMP_TO: u32 = 518_400;
pub const PERSISTENT_BUMP_THRESHOLD: u32 = 120_960;
pub const PERSISTENT_BUMP_TO: u32 = 1_036_800;

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LotStatus {
    Open,
    Paid,
    Settled,
    Cancelled,
}

/// A batch of one crop sold to one buyer at one price.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Lot {
    pub id: u64,
    pub buyer: Address,
    pub crop: Symbol,
    /// Token units per kilogram.
    pub price_per_kg: i128,
    pub total_kg: i128,
    pub status: LotStatus,
    /// Index of the next delivery `distribute` will pay.
    pub cursor: u32,
    /// Levy sent to the treasury so far.
    pub levy_total: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Delivery {
    pub farmer: Address,
    pub kg: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SettlementKey {
    Admin,
    Token,
    Voucher,
    Pool,
    Treasury,
    LevyBps,
    NextLotId,
    Lot(u64),
    Deliveries(u64),
}

pub fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_BUMP_THRESHOLD, INSTANCE_BUMP_TO);
}

fn instance_addr(env: &Env, key: &SettlementKey) -> Address {
    env.storage()
        .instance()
        .get(key)
        .expect("address set in constructor")
}

pub fn admin(env: &Env) -> Address {
    instance_addr(env, &SettlementKey::Admin)
}

pub fn token(env: &Env) -> Address {
    instance_addr(env, &SettlementKey::Token)
}

pub fn voucher(env: &Env) -> Address {
    instance_addr(env, &SettlementKey::Voucher)
}

pub fn pool(env: &Env) -> Address {
    instance_addr(env, &SettlementKey::Pool)
}

pub fn treasury(env: &Env) -> Address {
    instance_addr(env, &SettlementKey::Treasury)
}

pub fn levy_bps(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&SettlementKey::LevyBps)
        .unwrap_or(0)
}

pub fn lot(env: &Env, id: u64) -> Option<Lot> {
    let key = SettlementKey::Lot(id);
    let p = env.storage().persistent();
    let lot = p.get::<_, Lot>(&key);
    if lot.is_some() {
        p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
    }
    lot
}

pub fn set_lot(env: &Env, lot: &Lot) {
    let key = SettlementKey::Lot(lot.id);
    let p = env.storage().persistent();
    p.set(&key, lot);
    p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
}

pub fn deliveries(env: &Env, id: u64) -> Vec<Delivery> {
    let key = SettlementKey::Deliveries(id);
    let p = env.storage().persistent();
    match p.get::<_, Vec<Delivery>>(&key) {
        Some(v) => {
            p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
            v
        }
        None => Vec::new(env),
    }
}

pub fn set_deliveries(env: &Env, id: u64, v: &Vec<Delivery>) {
    let key = SettlementKey::Deliveries(id);
    let p = env.storage().persistent();
    p.set(&key, v);
    p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
}
