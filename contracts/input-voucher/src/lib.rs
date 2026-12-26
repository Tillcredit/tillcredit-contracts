#![no_std]
//! TillCredit input voucher.
//!
//! Holds the agro-dealer allowlist and each farmer's season credit line. A farmer can only
//! spend credit at an approved dealer, and the money goes from the pool straight to that
//! dealer. Repayments arrive from the harvest-settlement contract, or directly from a wallet.

mod error;
mod events;
mod pool;
mod storage;

use soroban_sdk::{contract, contractimpl, panic_with_error, token, Address, BytesN, Env};

pub use error::VoucherError;
use events::{
    CreditOpened, DealerApproved, DealerRevoked, DirectRepayment, Redeemed, RepaymentApplied,
    WrittenOff,
};
use pool::CreditPoolClient;
use storage::VoucherKey;
pub use storage::{CreditLine, CreditRecord};
use tillcredit_governance::{self as governance, Governance, Operated, PendingUpgrade};

/// Highest fee a line may carry: 5,000 bps = 50%.
pub const MAX_INTEREST_BPS: u32 = 5_000;
pub const BPS_DENOMINATOR: i128 = 10_000;

#[contract]
pub struct InputVoucher;

#[contractimpl]
impl InputVoucher {
    pub fn __constructor(env: Env, admin: Address, pool: Address) {
        let s = env.storage().instance();
        governance::init(&env, &admin);
        s.set(&VoucherKey::Pool, &pool);
        storage::bump_instance(&env);
    }

    /// One-time wiring of the harvest-settlement contract.
    pub fn set_settlement(env: Env, settlement: Address) {
        storage::bump_instance(&env);
        governance::require_admin(&env);
        if env.storage().instance().has(&VoucherKey::Settlement) {
            panic_with_error!(&env, VoucherError::SettlementAlreadySet);
        }
        env.storage()
            .instance()
            .set(&VoucherKey::Settlement, &settlement);
    }

    pub fn approve_dealer(env: Env, dealer: Address) {
        storage::bump_instance(&env);
        governance::require_admin(&env);
        storage::set_dealer(&env, &dealer, true);
        DealerApproved { dealer }.publish(&env);
    }

    pub fn revoke_dealer(env: Env, dealer: Address) {
        storage::bump_instance(&env);
        governance::require_admin(&env);
        storage::set_dealer(&env, &dealer, false);
        DealerRevoked { dealer }.publish(&env);
    }

    pub fn is_dealer(env: Env, dealer: Address) -> bool {
        storage::is_dealer(&env, &dealer)
    }

    /// Open a new season line. Operator only. Fails while the farmer still owes on a previous line,
    /// or while paused.
    pub fn open_credit(env: Env, farmer: Address, limit: i128, interest_bps: u32, expires_at: u64) {
        storage::bump_instance(&env);
        governance::require_not_paused(&env);
        governance::require_operator(&env);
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
        let mut record = storage::record(&env, &farmer);
        record.lines_opened += 1;
        storage::set_record(&env, &farmer, &record);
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
    /// Blocked while paused.
    pub fn redeem(env: Env, farmer: Address, dealer: Address, amount: i128, invoice: BytesN<32>) {
        storage::bump_instance(&env);
        governance::require_not_paused(&env);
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
        let mut record = storage::record(&env, &farmer);
        record.borrowed += amount;
        storage::set_record(&env, &farmer, &record);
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
        Self::book_repayment(&env, farmer, amount);
        amount
    }

    /// Pay down a farmer's debt from a wallet, before or without a harvest lot. `payer` may be
    /// the farmer or anyone helping them. Returns the debt left. Never paused.
    pub fn repay(env: Env, payer: Address, farmer: Address, amount: i128) -> i128 {
        storage::bump_instance(&env);
        payer.require_auth();
        if amount <= 0 {
            panic_with_error!(&env, VoucherError::InvalidAmount);
        }
        // Checked before any token moves; `book_repayment` checks again.
        if amount > Self::debt_of(env.clone(), farmer.clone()) {
            panic_with_error!(&env, VoucherError::RepaymentExceedsDebt);
        }
        let pool = storage::pool(&env);
        token::Client::new(&env, &CreditPoolClient::new(&env, &pool).token())
            .transfer(&payer, &pool, &amount);
        DirectRepayment {
            farmer: farmer.clone(),
            payer,
            amount,
        }
        .publish(&env);
        Self::book_repayment(&env, farmer, amount)
    }

    /// Write off a defaulted line. Unpaid principal becomes a pool loss. Returns that principal.
    pub fn write_off(env: Env, farmer: Address) -> i128 {
        storage::bump_instance(&env);
        governance::require_admin(&env);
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
        let mut record = storage::record(&env, &farmer);
        record.defaults += 1;
        record.written_off += principal;
        storage::set_record(&env, &farmer, &record);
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

    /// Lifetime borrowing and repayment history. All zeros for an unknown farmer.
    pub fn credit_record(env: Env, farmer: Address) -> CreditRecord {
        storage::record(&env, &farmer)
    }

    pub fn pool(env: Env) -> Address {
        storage::pool(&env)
    }

    pub fn settlement(env: Env) -> Option<Address> {
        env.storage().instance().get(&VoucherKey::Settlement)
    }
}

#[contractimpl(contracttrait)]
impl Governance for InputVoucher {}

#[contractimpl(contracttrait)]
impl Operated for InputVoucher {}

impl InputVoucher {
    /// Split `amount` into interest then principal, update the line, the farmer's record and
    /// the pool. Returns the debt left.
    fn book_repayment(env: &Env, farmer: Address, amount: i128) -> i128 {
        if amount <= 0 {
            panic_with_error!(env, VoucherError::InvalidAmount);
        }
        let mut line = match storage::credit(env, &farmer) {
            Some(l) => l,
            None => panic_with_error!(env, VoucherError::NoCreditLine),
        };
        if amount > line.principal + line.interest {
            panic_with_error!(env, VoucherError::RepaymentExceedsDebt);
        }

        let interest = amount.min(line.interest);
        let principal = amount - interest;
        line.interest -= interest;
        line.principal -= principal;
        storage::set_credit(env, &farmer, &line);
        let left = line.principal + line.interest;

        let mut record = storage::record(env, &farmer);
        record.repaid += amount;
        if left == 0 {
            record.debts_cleared += 1;
        }
        storage::set_record(env, &farmer, &record);

        CreditPoolClient::new(env, &storage::pool(env)).record_repayment(&principal, &interest);
        RepaymentApplied {
            farmer,
            principal,
            interest,
        }
        .publish(env);
        left
    }
}

#[cfg(test)]
mod test;
