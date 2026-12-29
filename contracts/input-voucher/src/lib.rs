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
    CreditOpened, DealerApproved, DealerProposed, DealerRevoked, DirectRepayment, DueExtended,
    GuardianChanged, GuardianProposed, LimitsChanged, LimitsProposed, Redeemed, RepaidLate,
    RepaymentApplied, WrittenOff,
};
use pool::CreditPoolClient;
use storage::VoucherKey;
pub use storage::{CreditLine, CreditRecord, DealerWindow, Limits};
use tillcredit_governance::{self as governance, Governance, Operated, PendingUpgrade};

/// Highest fee a line may carry: 5,000 bps = 50%.
pub const MAX_INTEREST_BPS: u32 = 5_000;
pub const BPS_DENOMINATOR: i128 = 10_000;
/// Length of the window that `Limits::max_dealer_window` applies to: 30 days.
pub const DEALER_WINDOW: u64 = 30 * 24 * 60 * 60;
/// A debt is due this long after the line stops being spendable, unless extended: 90 days, to
/// leave time for the harvest to be sold.
pub const REPAY_GRACE: u64 = 90 * 24 * 60 * 60;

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

    /// Allow a dealer to be paid. With a guardian set, this only proposes the dealer, and
    /// `confirm_dealer` allows it: one person cannot approve their own shop and lend to it.
    pub fn approve_dealer(env: Env, dealer: Address) {
        storage::bump_instance(&env);
        governance::require_admin(&env);
        if storage::guardian(&env).is_some() && !storage::is_dealer(&env, &dealer) {
            storage::set_pending_dealer(&env, &dealer, true);
            DealerProposed { dealer }.publish(&env);
            return;
        }
        storage::set_dealer(&env, &dealer, true);
        DealerApproved { dealer }.publish(&env);
    }

    /// The guardian allows a dealer the admin proposed.
    pub fn confirm_dealer(env: Env, dealer: Address) {
        storage::bump_instance(&env);
        Self::require_guardian(&env);
        if !storage::is_pending_dealer(&env, &dealer) {
            panic_with_error!(&env, VoucherError::NothingToConfirm);
        }
        storage::set_pending_dealer(&env, &dealer, false);
        storage::set_dealer(&env, &dealer, true);
        DealerApproved { dealer }.publish(&env);
    }

    pub fn is_pending_dealer(env: Env, dealer: Address) -> bool {
        storage::is_pending_dealer(&env, &dealer)
    }

    /// Name a guardian: someone independent of the co-op's admin, ideally chosen by the funders.
    /// The first one must accept with `confirm_guardian`. After that, only the current guardian
    /// can confirm a replacement, so the admin cannot remove them.
    pub fn propose_guardian(env: Env, guardian: Address) {
        storage::bump_instance(&env);
        governance::require_admin(&env);
        env.storage()
            .instance()
            .set(&VoucherKey::PendingGuardian, &guardian);
        GuardianProposed { guardian }.publish(&env);
    }

    /// Signed by the current guardian, or by the new one if there is none yet. `guardian` must be
    /// the proposed address, so it cannot be swapped while someone is signing.
    pub fn confirm_guardian(env: Env, guardian: Address) {
        storage::bump_instance(&env);
        let s = env.storage().instance();
        if s.get(&VoucherKey::PendingGuardian) != Some(guardian.clone()) {
            panic_with_error!(&env, VoucherError::NothingToConfirm);
        }
        storage::guardian(&env)
            .unwrap_or_else(|| guardian.clone())
            .require_auth();
        s.set(&VoucherKey::Guardian, &guardian);
        s.remove(&VoucherKey::PendingGuardian);
        GuardianChanged { guardian }.publish(&env);
    }

    pub fn guardian(env: Env) -> Option<Address> {
        storage::guardian(&env)
    }

    /// Set the lending caps. Zero means no cap. Tighter caps apply at once. With a guardian set,
    /// looser ones wait for `confirm_limits`. Existing lines keep their size.
    pub fn set_limits(env: Env, limits: Limits) {
        storage::bump_instance(&env);
        governance::require_admin(&env);
        if limits.max_line < 0 || limits.max_dealer_window < 0 {
            panic_with_error!(&env, VoucherError::InvalidAmount);
        }
        let now = storage::limits(&env);
        let looser = |new: i128, old: i128| old != 0 && (new == 0 || new > old);
        if storage::guardian(&env).is_some()
            && (looser(limits.max_line, now.max_line)
                || looser(limits.max_dealer_window, now.max_dealer_window))
        {
            env.storage()
                .instance()
                .set(&VoucherKey::PendingLimits, &limits);
            LimitsProposed {
                max_line: limits.max_line,
                max_dealer_window: limits.max_dealer_window,
            }
            .publish(&env);
            return;
        }
        Self::apply_limits(&env, limits);
    }

    /// The guardian accepts the looser caps the admin proposed. `expected` must be exactly what
    /// was proposed, so the caps cannot be swapped while the guardian is signing.
    pub fn confirm_limits(env: Env, expected: Limits) {
        storage::bump_instance(&env);
        Self::require_guardian(&env);
        if Self::pending_limits(env.clone()) != Some(expected.clone()) {
            panic_with_error!(&env, VoucherError::NothingToConfirm);
        }
        Self::apply_limits(&env, expected);
    }

    pub fn limits(env: Env) -> Limits {
        storage::limits(&env)
    }

    pub fn pending_limits(env: Env) -> Option<Limits> {
        env.storage().instance().get(&VoucherKey::PendingLimits)
    }

    /// What `dealer` has received in the current 30-day window.
    pub fn dealer_window(env: Env, dealer: Address) -> DealerWindow {
        Self::current_window(&env, &dealer)
    }

    pub fn revoke_dealer(env: Env, dealer: Address) {
        storage::bump_instance(&env);
        governance::require_admin(&env);
        storage::set_dealer(&env, &dealer, false);
        storage::set_pending_dealer(&env, &dealer, false);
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
        let max_line = storage::limits(&env).max_line;
        if max_line > 0 && limit > max_line {
            panic_with_error!(&env, VoucherError::LineTooLarge);
        }
        if let Some(line) = storage::credit(&env, &farmer) {
            if line.principal + line.interest > 0 {
                panic_with_error!(&env, VoucherError::OutstandingDebt);
            }
        }
        storage::set_due(&env, &farmer, None);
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
        let cap = storage::limits(&env).max_dealer_window;
        let mut window = Self::current_window(&env, &dealer);
        window.spent += amount;
        if cap > 0 && window.spent > cap {
            panic_with_error!(&env, VoucherError::DealerCapReached);
        }
        storage::set_dealer_window(&env, &dealer, &window);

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

    /// Write off a defaulted line, once its due date has passed. Unpaid principal is taken from
    /// the co-op's reserve first, then becomes a pool loss. Returns that principal.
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
        if env.ledger().timestamp() <= Self::due_date(&env, &farmer, &line) {
            panic_with_error!(&env, VoucherError::NotDueYet);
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

    /// When the farmer's current debt is due. `None` without a credit line. There is no penalty
    /// fee: a late repayment is counted in `late_repayments`.
    pub fn due_at(env: Env, farmer: Address) -> Option<u64> {
        storage::credit(&env, &farmer).map(|l| Self::due_date(&env, &farmer, &l))
    }

    /// Give a farmer more time, for example after a drought. It can only move later. Operator only.
    pub fn extend_due(env: Env, farmer: Address, due_at: u64) {
        storage::bump_instance(&env);
        governance::require_operator(&env);
        let line = match storage::credit(&env, &farmer) {
            Some(l) => l,
            None => panic_with_error!(&env, VoucherError::NoCreditLine),
        };
        if due_at <= Self::due_date(&env, &farmer, &line) {
            panic_with_error!(&env, VoucherError::InvalidDueDate);
        }
        storage::set_due(&env, &farmer, Some(due_at));
        DueExtended { farmer, due_at }.publish(&env);
    }

    /// How many times the farmer cleared a debt after its due date.
    pub fn late_repayments(env: Env, farmer: Address) -> u32 {
        storage::late(&env, &farmer)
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
    fn require_guardian(env: &Env) {
        match storage::guardian(env) {
            Some(g) => g.require_auth(),
            None => panic_with_error!(env, VoucherError::NothingToConfirm),
        }
    }

    /// Any earlier proposal is dropped, so it cannot be confirmed later by surprise.
    fn apply_limits(env: &Env, limits: Limits) {
        let s = env.storage().instance();
        s.set(&VoucherKey::Limits, &limits);
        s.remove(&VoucherKey::PendingLimits);
        LimitsChanged {
            max_line: limits.max_line,
            max_dealer_window: limits.max_dealer_window,
        }
        .publish(env);
    }

    fn current_window(env: &Env, dealer: &Address) -> DealerWindow {
        let now = env.ledger().timestamp();
        let w = storage::dealer_window(env, dealer);
        if now >= w.start + DEALER_WINDOW {
            return DealerWindow {
                start: now,
                spent: 0,
            };
        }
        w
    }

    fn due_date(env: &Env, farmer: &Address, line: &CreditLine) -> u64 {
        storage::due(env, farmer).unwrap_or(line.expires_at.saturating_add(REPAY_GRACE))
    }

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
            let due_at = Self::due_date(env, &farmer, &line);
            if env.ledger().timestamp() > due_at {
                storage::set_late(env, &farmer, storage::late(env, &farmer) + 1);
                RepaidLate {
                    farmer: farmer.clone(),
                    due_at,
                }
                .publish(env);
            }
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
