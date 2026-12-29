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
    /// Id of the oldest withdrawal that may still be waiting.
    QueueHead,
    /// Id the next queued withdrawal will get.
    QueueTail,
    /// Shares locked in the queue.
    QueuedShares,
    Ticket(u64),
    // Added in v0.4.0. Missing keys read as zero: no reserve, and none required.
    /// The co-op's own tokens that absorb losses first. Not part of `Liquid`.
    Reserve,
    MinReserveBps,
}

/// A withdrawal waiting for repayments to come in.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ticket {
    pub funder: Address,
    /// Shares still to be paid. Priced when they are paid, not when they were queued.
    pub shares: i128,
}

/// The withdrawal queue at a glance.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Queue {
    /// Tickets with `head <= id < tail` may be waiting. Cancelled ones leave gaps.
    pub head: u64,
    pub tail: u64,
    pub shares: i128,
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

// Queue keys were added in v0.3.0. A pool upgraded from v0.2.0 has none of them, which reads as
// an empty queue.
pub fn queue(env: &Env) -> Queue {
    let s = env.storage().instance();
    Queue {
        head: s.get(&PoolKey::QueueHead).unwrap_or(0),
        tail: s.get(&PoolKey::QueueTail).unwrap_or(0),
        shares: s.get(&PoolKey::QueuedShares).unwrap_or(0),
    }
}

pub fn set_queue(env: &Env, q: &Queue) {
    let s = env.storage().instance();
    s.set(&PoolKey::QueueHead, &q.head);
    s.set(&PoolKey::QueueTail, &q.tail);
    s.set(&PoolKey::QueuedShares, &q.shares);
}

pub fn ticket(env: &Env, id: u64) -> Option<Ticket> {
    let key = PoolKey::Ticket(id);
    let p = env.storage().persistent();
    let t = p.get::<_, Ticket>(&key);
    if t.is_some() {
        p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
    }
    t
}

pub fn set_ticket(env: &Env, id: u64, t: &Ticket) {
    let key = PoolKey::Ticket(id);
    let p = env.storage().persistent();
    p.set(&key, t);
    p.extend_ttl(&key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
}

pub fn remove_ticket(env: &Env, id: u64) {
    env.storage().persistent().remove(&PoolKey::Ticket(id));
}

pub fn reserve(env: &Env) -> i128 {
    env.storage().instance().get(&PoolKey::Reserve).unwrap_or(0)
}

pub fn set_reserve(env: &Env, v: i128) {
    env.storage().instance().set(&PoolKey::Reserve, &v);
}

pub fn min_reserve_bps(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&PoolKey::MinReserveBps)
        .unwrap_or(0)
}

pub fn set_min_reserve_bps(env: &Env, v: u32) {
    env.storage().instance().set(&PoolKey::MinReserveBps, &v);
}
