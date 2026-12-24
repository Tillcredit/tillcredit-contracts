use soroban_sdk::{contracttype, Address, Env};

pub const INSTANCE_BUMP_THRESHOLD: u32 = 120_960;
pub const INSTANCE_BUMP_TO: u32 = 518_400;
pub const PERSISTENT_BUMP_THRESHOLD: u32 = 120_960;
pub const PERSISTENT_BUMP_TO: u32 = 1_036_800;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PoolKey {
    Token,
    Voucher,
    TotalShares,
    Outstanding,
    /// Tokens the pool has booked as its own. Direct transfers are not counted.
    Liquid,
    Shares(Address),
}

pub fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_BUMP_THRESHOLD, INSTANCE_BUMP_TO);
}

// Instance values below are written in the constructor, so a missing value is unreachable.
// `expect` documents that invariant; it is not used on user-controlled data.

pub fn token(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&PoolKey::Token)
        .expect("token set in constructor")
}

pub fn total_shares(env: &Env) -> i128 {
    env.storage()
        .instance()
        .get(&PoolKey::TotalShares)
        .unwrap_or(0)
}

pub fn set_total_shares(env: &Env, v: i128) {
    env.storage().instance().set(&PoolKey::TotalShares, &v);
}

pub fn outstanding(env: &Env) -> i128 {
    env.storage()
        .instance()
        .get(&PoolKey::Outstanding)
        .unwrap_or(0)
}

pub fn set_outstanding(env: &Env, v: i128) {
    env.storage().instance().set(&PoolKey::Outstanding, &v);
}

pub fn liquid(env: &Env) -> i128 {
    env.storage().instance().get(&PoolKey::Liquid).unwrap_or(0)
}

pub fn set_liquid(env: &Env, v: i128) {
    env.storage().instance().set(&PoolKey::Liquid, &v);
}

pub fn shares(env: &Env, funder: &Address) -> i128 {
    let key = PoolKey::Shares(funder.clone());
    let p = env.storage().persistent();
    match p.get::<_, i128>(&key) {
        Some(v) => {
            p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
            v
        }
        None => 0,
    }
}

pub fn set_shares(env: &Env, funder: &Address, v: i128) {
    let key = PoolKey::Shares(funder.clone());
    let p = env.storage().persistent();
    if v == 0 {
        p.remove(&key);
    } else {
        p.set(&key, &v);
        p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
    }
}
