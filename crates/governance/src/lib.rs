#![no_std]
// `GovernanceKey` variants share a prefix on purpose; the lint fires inside `contracttype`.
#![allow(clippy::enum_variant_names)]
//! Admin controls shared by the three TillCredit contracts.
//!
//! - **Two-step admin transfer**: a typo in the new address cannot lose the contract.
//! - **Pause**: stops new money going in or out on credit. Each contract decides which calls
//!   it blocks; exits (funder withdrawals, farmer payouts, repayments) are never blocked.
//! - **Operator** (`Operated`, where a contract has daily work): a separate key for field staff.
//!   It cannot change dealers, fees, wiring, code or the admin.
//! - **Timelocked upgrade**: new code is announced on-chain at least `UPGRADE_DELAY` seconds
//!   before it can run, so funders can read it and leave first.

use soroban_sdk::{
    contracterror, contractevent, contracttrait, contracttype, panic_with_error, Address, BytesN,
    ContractExecutable, Env,
};

/// Seconds between announcing an upgrade and being able to apply it: 3 days.
pub const UPGRADE_DELAY: u64 = 3 * 24 * 60 * 60;

/// Codes start at 100 so they never collide with a contract's own errors.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum GovernanceError {
    Paused = 100,
    NoPendingAdmin = 101,
    NoPendingUpgrade = 102,
    UpgradeTooEarly = 103,
}

/// The `Gov` prefix keeps these keys apart from the host contract's own instance keys, which
/// are encoded by variant name only.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GovernanceKey {
    GovAdmin,
    GovPendingAdmin,
    GovPaused,
    GovPendingUpgrade,
    GovOperator,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingUpgrade {
    pub wasm_hash: BytesN<32>,
    /// Unix seconds from which the upgrade may be applied.
    pub ready_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminProposed {
    #[topic]
    pub new_admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminChanged {
    #[topic]
    pub new_admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperatorChanged {
    #[topic]
    pub operator: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PauseChanged {
    pub paused: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpgradeScheduled {
    pub wasm_hash: BytesN<32>,
    pub ready_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpgradeCancelled {
    pub wasm_hash: BytesN<32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Upgraded {
    pub wasm_hash: BytesN<32>,
}

/// Store the first admin. Call once, from the constructor.
pub fn init(env: &Env, admin: &Address) {
    env.storage()
        .instance()
        .set(&GovernanceKey::GovAdmin, admin);
}

pub fn admin(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&GovernanceKey::GovAdmin)
        .expect("admin set in constructor")
}

pub fn require_admin(env: &Env) {
    admin(env).require_auth();
}

/// The address that runs daily work. The admin does it until an operator is named.
pub fn operator(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&GovernanceKey::GovOperator)
        .unwrap_or_else(|| admin(env))
}

pub fn require_operator(env: &Env) {
    operator(env).require_auth();
}

pub fn is_paused(env: &Env) -> bool {
    env.storage()
        .instance()
        .get(&GovernanceKey::GovPaused)
        .unwrap_or(false)
}

pub fn require_not_paused(env: &Env) {
    if is_paused(env) {
        panic_with_error!(env, GovernanceError::Paused);
    }
}

fn set_paused(env: &Env, paused: bool) {
    require_admin(env);
    env.storage()
        .instance()
        .set(&GovernanceKey::GovPaused, &paused);
    PauseChanged { paused }.publish(env);
}

fn pending(env: &Env) -> PendingUpgrade {
    match env
        .storage()
        .instance()
        .get(&GovernanceKey::GovPendingUpgrade)
    {
        Some(p) => p,
        None => panic_with_error!(env, GovernanceError::NoPendingUpgrade),
    }
}

/// Entry points of the contracts that have daily work to delegate.
#[contracttrait]
pub trait Operated {
    fn operator(env: &Env) -> Address {
        operator(env)
    }

    /// Hand daily work to `operator`, replacing the previous one at once. For several people,
    /// use one Stellar account with several signers. Name the admin to take the work back.
    fn set_operator(env: &Env, operator: Address) {
        require_admin(env);
        env.storage()
            .instance()
            .set(&GovernanceKey::GovOperator, &operator);
        OperatorChanged { operator }.publish(env);
    }
}

/// Entry points every TillCredit contract exports.
#[contracttrait]
pub trait Governance {
    fn admin(env: &Env) -> Address {
        admin(env)
    }

    fn pending_admin(env: &Env) -> Option<Address> {
        env.storage()
            .instance()
            .get(&GovernanceKey::GovPendingAdmin)
    }

    /// Step 1 of 2: the admin names a successor. Calling again replaces the proposal.
    fn propose_admin(env: &Env, new_admin: Address) {
        require_admin(env);
        env.storage()
            .instance()
            .set(&GovernanceKey::GovPendingAdmin, &new_admin);
        AdminProposed { new_admin }.publish(env);
    }

    /// Step 2 of 2: the successor signs, which proves the address is controlled by someone.
    fn accept_admin(env: &Env) {
        let s = env.storage().instance();
        let new_admin: Address = match s.get(&GovernanceKey::GovPendingAdmin) {
            Some(a) => a,
            None => panic_with_error!(env, GovernanceError::NoPendingAdmin),
        };
        new_admin.require_auth();
        s.set(&GovernanceKey::GovAdmin, &new_admin);
        s.remove(&GovernanceKey::GovPendingAdmin);
        AdminChanged { new_admin }.publish(env);
    }

    fn paused(env: &Env) -> bool {
        is_paused(env)
    }

    fn pause(env: &Env) {
        set_paused(env, true);
    }

    fn unpause(env: &Env) {
        set_paused(env, false);
    }

    fn pending_upgrade(env: &Env) -> Option<PendingUpgrade> {
        env.storage()
            .instance()
            .get(&GovernanceKey::GovPendingUpgrade)
    }

    /// Announce new code. Returns the unix time from which `apply_upgrade` will work.
    /// Scheduling again replaces the hash and restarts the delay.
    fn schedule_upgrade(env: &Env, wasm_hash: BytesN<32>) -> u64 {
        require_admin(env);
        let ready_at = env.ledger().timestamp() + UPGRADE_DELAY;
        env.storage().instance().set(
            &GovernanceKey::GovPendingUpgrade,
            &PendingUpgrade {
                wasm_hash: wasm_hash.clone(),
                ready_at,
            },
        );
        UpgradeScheduled {
            wasm_hash,
            ready_at,
        }
        .publish(env);
        ready_at
    }

    fn cancel_upgrade(env: &Env) {
        require_admin(env);
        let p = pending(env);
        env.storage()
            .instance()
            .remove(&GovernanceKey::GovPendingUpgrade);
        UpgradeCancelled {
            wasm_hash: p.wasm_hash,
        }
        .publish(env);
    }

    /// Switch to the announced code once the delay has passed.
    fn apply_upgrade(env: &Env) {
        require_admin(env);
        let p = pending(env);
        if env.ledger().timestamp() < p.ready_at {
            panic_with_error!(env, GovernanceError::UpgradeTooEarly);
        }
        env.storage()
            .instance()
            .remove(&GovernanceKey::GovPendingUpgrade);
        env.deployer()
            .update_current_contract(ContractExecutable::Wasm(p.wasm_hash.clone()));
        Upgraded {
            wasm_hash: p.wasm_hash,
        }
        .publish(env);
    }
}
