#![no_std]
//! TillCredit input voucher.
//!
//! Holds the agro-dealer allowlist and each farmer's season credit line. A farmer can only
//! spend credit at an approved dealer, and the money goes from the pool straight to that
//! dealer. Repayments arrive only from the harvest-settlement contract.

mod error;
mod events;
mod pool;
mod storage;

use soroban_sdk::{contract, contractimpl, panic_with_error, Address, BytesN, Env};

pub use error::VoucherError;
use events::{CreditOpened, DealerApproved, DealerRevoked, Redeemed, RepaymentApplied, WrittenOff};
use pool::CreditPoolClient;
pub use storage::CreditLine;
use storage::VoucherKey;

/// Highest fee a line may carry: 5,000 bps = 50%.
pub const MAX_INTEREST_BPS: u32 = 5_000;
pub const BPS_DENOMINATOR: i128 = 10_000;

#[contract]
pub struct InputVoucher;

#[contractimpl]
impl InputVoucher {
    pub fn __constructor(env: Env, admin: Address, pool: Address) {
        let s = env.storage().instance();
        s.set(&VoucherKey::Admin, &admin);
        s.set(&VoucherKey::Pool, &pool);
        storage::bump_instance(&env);
    }

    /// One-time wiring of the harvest-settlement contract.
    pub fn set_settlement(env: Env, settlement: Address) {
        storage::bump_instance(&env);
        storage::admin(&env).require_auth();
        if env.storage().instance().has(&VoucherKey::Settlement) {
            panic_with_error!(&env, VoucherError::SettlementAlreadySet);
        }
        env.storage()
            .instance()
            .set(&VoucherKey::Settlement, &settlement);
    }

    pub fn approve_dealer(env: Env, dealer: Address) {
        storage::bump_instance(&env);
        storage::admin(&env).require_auth();
        storage::set_dealer(&env, &dealer, true);
        DealerApproved { dealer }.publish(&env);
    }

    pub fn revoke_dealer(env: Env, dealer: Address) {
        storage::bump_instance(&env);
        storage::admin(&env).require_auth();
        storage::set_dealer(&env, &dealer, false);
        DealerRevoked { dealer }.publish(&env);
    }

    pub fn is_dealer(env: Env, dealer: Address) -> bool {
        storage::is_dealer(&env, &dealer)
    }

    /// Open a new season line. Fails while the farmer still owes on a previous line.
    pub fn open_credit(env: Env, farmer: Address, limit: i128, interest_bps: u32, expires_at: u64) {
        storage::bump_instance(&env);
        storage::admin(&env).require_auth();
        if limit <= 0 {
            panic_with_error!(&env, VoucherError::InvalidAmount);
        }
        if interest_bps > MAX_INTEREST_BPS {
            panic_with_error!(&env, VoucherError::RateTooHigh);
        }
        if expires_at <= env.ledger().timestamp() {
            panic_with_error!(&env, VoucherError::InvalidExpiry);
        }
        if let Some(line) = storage::credit(&env, &farmer) {
            if line.principal + line.interest > 0 {
                panic_with_error!(&env, VoucherError::OutstandingDebt);
            }
        }
        storage::set_credit(
            &env,
            &farmer,
            &CreditLine {
                limit,
                drawn: 0,
                principal: 0,
                interest: 0,
                interest_bps,
                expires_at,
            },
        );
        CreditOpened {
            farmer,
            limit,
            interest_bps,
            expires_at,
        }
        .publish(&env);
    }

    /// Farmer spends `amount` of credit at an approved dealer. The pool pays the dealer.
    /// `invoice` is the SHA-256 of the dealer's receipt, kept for audit.
    pub fn redeem(env: Env, farmer: Address, dealer: Address, amount: i128, invoice: BytesN<32>) {
        storage::bump_instance(&env);
        farmer.require_auth();
        if amount <= 0 {
            panic_with_error!(&env, VoucherError::InvalidAmount);
        }
        if !storage::is_dealer(&env, &dealer) {
            panic_with_error!(&env, VoucherError::DealerNotApproved);
        }
        let mut line = match storage::credit(&env, &farmer) {
            Some(l) => l,
            None => panic_with_error!(&env, VoucherError::NoCreditLine),
        };
        if env.ledger().timestamp() > line.expires_at {
            panic_with_error!(&env, VoucherError::CreditExpired);
        }
        if line.drawn + amount > line.limit {
            panic_with_error!(&env, VoucherError::LimitExceeded);
        }

        CreditPoolClient::new(&env, &storage::pool(&env)).disburse(&dealer, &amount);

        let fee = amount * line.interest_bps as i128 / BPS_DENOMINATOR;
        line.drawn += amount;
        line.principal += amount;
        line.interest += fee;
        storage::set_credit(&env, &farmer, &line);
        Redeemed {
            farmer,
            dealer,
            amount,
            fee,
            invoice,
        }
        .publish(&env);
    }

    /// Apply a repayment whose tokens the settlement contract has already sent to the pool.
    /// Interest is paid first, then principal. Settlement contract only.
    pub fn apply_repayment(env: Env, farmer: Address, amount: i128) -> i128 {
        storage::bump_instance(&env);
        match env
            .storage()
            .instance()
            .get::<_, Address>(&VoucherKey::Settlement)
        {
            Some(s) => s.require_auth(),
            None => panic_with_error!(&env, VoucherError::SettlementNotSet),
        }
        if amount <= 0 {
            panic_with_error!(&env, VoucherError::InvalidAmount);
        }
        let mut line = match storage::credit(&env, &farmer) {
            Some(l) => l,
            None => panic_with_error!(&env, VoucherError::NoCreditLine),
        };
        if amount > line.principal + line.interest {
            panic_with_error!(&env, VoucherError::RepaymentExceedsDebt);
        }

        let interest_paid = if amount < line.interest {
            amount
        } else {
            line.interest
        };
        let principal_paid = amount - interest_paid;
        line.interest -= interest_paid;
        line.principal -= principal_paid;
        storage::set_credit(&env, &farmer, &line);

        CreditPoolClient::new(&env, &storage::pool(&env))
            .record_repayment(&principal_paid, &interest_paid);
        RepaymentApplied {
            farmer,
            principal: principal_paid,
            interest: interest_paid,
        }
        .publish(&env);
        amount
    }

    /// Write off a defaulted line. Unpaid principal becomes a pool loss. Returns that principal.
    pub fn write_off(env: Env, farmer: Address) -> i128 {
        storage::bump_instance(&env);
        storage::admin(&env).require_auth();
        let mut line = match storage::credit(&env, &farmer) {
            Some(l) => l,
            None => panic_with_error!(&env, VoucherError::NoCreditLine),
        };
        let principal = line.principal;
        let interest = line.interest;
        if principal + interest == 0 {
            panic_with_error!(&env, VoucherError::InvalidAmount);
        }
        if principal > 0 {
            CreditPoolClient::new(&env, &storage::pool(&env)).record_loss(&principal);
        }
        line.principal = 0;
        line.interest = 0;
        storage::set_credit(&env, &farmer, &line);
        WrittenOff {
            farmer,
            principal,
            interest,
        }
        .publish(&env);
        principal
    }

    pub fn debt_of(env: Env, farmer: Address) -> i128 {
        storage::credit(&env, &farmer)
            .map(|l| l.principal + l.interest)
            .unwrap_or(0)
    }

    pub fn credit_line(env: Env, farmer: Address) -> Option<CreditLine> {
        storage::credit(&env, &farmer)
    }

    pub fn admin(env: Env) -> Address {
        storage::admin(&env)
    }

    pub fn pool(env: Env) -> Address {
        storage::pool(&env)
    }

    pub fn settlement(env: Env) -> Option<Address> {
        env.storage().instance().get(&VoucherKey::Settlement)
    }
}

#[cfg(test)]
mod test;
