#![no_std]
//! TillCredit credit pool.
//!
//! Funders deposit a stablecoin and receive shares. The input-voucher contract draws from the
//! pool to pay agro-dealers and reports repayments and losses back. Share value rises with
//! interest and falls with write-offs.

mod error;
mod events;
mod storage;

use soroban_sdk::{contract, contractimpl, panic_with_error, token, Address, BytesN, Env};

pub use error::PoolError;
use events::{
    Deposited, Disbursed, LossRecorded, MinReserveChanged, Repaid, ReserveAdded, ReserveRemoved,
    ReserveUsed, WithdrawalFilled, WithdrawalQueued, WithdrawalReturned, Withdrawn,
};
use storage::PoolKey;
pub use storage::{Queue, Ticket};
use tillcredit_governance::{self as governance, Governance, PendingUpgrade};

/// Queued withdrawals handled per `process_withdrawals` call, to stay inside transaction limits.
pub const MAX_QUEUE_BATCH: u32 = 10;
pub const BPS_DENOMINATOR: i128 = 10_000;

#[contract]
pub struct CreditPool;

#[contractimpl]
impl CreditPool {
    pub fn __constructor(env: Env, admin: Address, token: Address) {
        let s = env.storage().instance();
        governance::init(&env, &admin);
        s.set(&PoolKey::Token, &token);
        s.set(&PoolKey::TotalShares, &0i128);
        s.set(&PoolKey::Outstanding, &0i128);
        s.set(&PoolKey::Liquid, &0i128);
        storage::bump_instance(&env);
    }

    /// One-time wiring of the input-voucher contract, the only address allowed to draw funds.
    pub fn set_voucher(env: Env, voucher: Address) {
        storage::bump_instance(&env);
        governance::require_admin(&env);
        if env.storage().instance().has(&PoolKey::Voucher) {
            panic_with_error!(&env, PoolError::VoucherAlreadySet);
        }
        env.storage().instance().set(&PoolKey::Voucher, &voucher);
    }

    /// Deposit `amount` of the pool token. Returns shares minted. Blocked while paused.
    pub fn deposit(env: Env, funder: Address, amount: i128) -> i128 {
        storage::bump_instance(&env);
        governance::require_not_paused(&env);
        funder.require_auth();
        if amount <= 0 {
            panic_with_error!(&env, PoolError::InvalidAmount);
        }
        let total_shares = storage::total_shares(&env);
        let total_assets = Self::total_assets(env.clone());
        if total_shares > 0 && total_assets == 0 {
            panic_with_error!(&env, PoolError::PoolDepleted);
        }
        let shares = if total_shares == 0 {
            amount
        } else {
            amount * total_shares / total_assets
        };
        if shares <= 0 {
            panic_with_error!(&env, PoolError::ZeroShares);
        }

        token::Client::new(&env, &storage::token(&env)).transfer(
            &funder,
            env.current_contract_address(),
            &amount,
        );

        storage::set_liquid(&env, storage::liquid(&env) + amount);
        storage::set_total_shares(&env, total_shares + shares);
        storage::set_shares(&env, &funder, storage::shares(&env, &funder) + shares);
        Deposited {
            funder,
            amount,
            shares,
        }
        .publish(&env);
        shares
    }

    /// Burn `shares` and pay out their current value. Limited by `available`, so nobody can jump
    /// ahead of the withdrawal queue. Never paused: funders can always leave with what is free.
    pub fn withdraw(env: Env, funder: Address, shares: i128) -> i128 {
        storage::bump_instance(&env);
        funder.require_auth();
        if shares <= 0 {
            panic_with_error!(&env, PoolError::InvalidAmount);
        }
        let owned = storage::shares(&env, &funder);
        if shares > owned {
            panic_with_error!(&env, PoolError::InsufficientShares);
        }
        let total_shares = storage::total_shares(&env);
        let amount = shares * Self::total_assets(env.clone()) / total_shares;
        if amount > Self::available(env.clone()) {
            panic_with_error!(&env, PoolError::InsufficientLiquidity);
        }

        storage::set_liquid(&env, storage::liquid(&env) - amount);
        storage::set_total_shares(&env, total_shares - shares);
        storage::set_shares(&env, &funder, owned - shares);
        token::Client::new(&env, &storage::token(&env)).transfer(
            &env.current_contract_address(),
            &funder,
            &amount,
        );
        Withdrawn {
            funder,
            amount,
            shares,
        }
        .publish(&env);
        amount
    }

    /// Join the withdrawal queue when the money is lent out. Locks `shares` and returns a ticket
    /// id. Queued shares keep earning and keep taking losses until they are paid. While anyone is
    /// waiting, their money is not lent out again. Never paused.
    pub fn request_withdrawal(env: Env, funder: Address, shares: i128) -> u64 {
        storage::bump_instance(&env);
        funder.require_auth();
        if shares <= 0 {
            panic_with_error!(&env, PoolError::InvalidAmount);
        }
        let owned = storage::shares(&env, &funder);
        if shares > owned {
            panic_with_error!(&env, PoolError::InsufficientShares);
        }
        if Self::value_of(&env, shares) == 0 {
            panic_with_error!(&env, PoolError::NothingToWithdraw);
        }
        let mut queue = storage::queue(&env);
        let id = queue.tail;
        queue.tail += 1;
        queue.shares += shares;
        storage::set_queue(&env, &queue);
        storage::set_shares(&env, &funder, owned - shares);
        storage::set_ticket(
            &env,
            id,
            &Ticket {
                funder: funder.clone(),
                shares,
            },
        );
        WithdrawalQueued { id, funder, shares }.publish(&env);
        id
    }

    /// Leave the queue. Returns the shares that were still waiting to the funder.
    pub fn cancel_withdrawal(env: Env, id: u64) -> i128 {
        storage::bump_instance(&env);
        let ticket = match storage::ticket(&env, id) {
            Some(t) => t,
            None => panic_with_error!(&env, PoolError::TicketNotFound),
        };
        ticket.funder.require_auth();
        let mut queue = storage::queue(&env);
        queue.shares -= ticket.shares;
        storage::set_queue(&env, &queue);
        Self::return_ticket(&env, id, &ticket);
        ticket.shares
    }

    /// Pay waiting withdrawals from liquid funds, oldest first, at today's share price. The
    /// oldest is paid in part if there is not enough for all of it. Looks at up to `max` tickets
    /// (capped at `MAX_QUEUE_BATCH`). Anyone may call it: money can only go to the funder on the
    /// ticket. A funder the token refuses to pay gets their shares back, so one bad account never
    /// blocks the queue. Never paused. Returns the shares still waiting.
    pub fn process_withdrawals(env: Env, max: u32) -> i128 {
        storage::bump_instance(&env);
        if max == 0 {
            panic_with_error!(&env, PoolError::InvalidAmount);
        }
        let token = token::Client::new(&env, &storage::token(&env));
        let mut queue = storage::queue(&env);
        for _ in 0..max.min(MAX_QUEUE_BATCH) {
            let liquid = storage::liquid(&env);
            if queue.head == queue.tail || liquid == 0 {
                break;
            }
            let id = queue.head;
            let mut ticket = match storage::ticket(&env, id) {
                Some(t) => t,
                None => {
                    queue.head += 1; // cancelled earlier
                    continue;
                }
            };
            let total_shares = storage::total_shares(&env);
            let total_assets = Self::total_assets(env.clone());
            let shares = if Self::value_of(&env, ticket.shares) <= liquid {
                ticket.shares
            } else {
                liquid * total_shares / total_assets
            };
            let amount = shares * total_assets / total_shares;
            if amount == 0 && shares < ticket.shares {
                break; // not enough liquid funds for even one unit of this ticket
            }
            let paid = amount > 0
                && matches!(
                    token.try_transfer(&env.current_contract_address(), &ticket.funder, &amount),
                    Ok(Ok(()))
                );
            if !paid {
                queue.shares -= ticket.shares;
                queue.head += 1;
                Self::return_ticket(&env, id, &ticket);
                continue;
            }
            storage::set_liquid(&env, liquid - amount);
            storage::set_total_shares(&env, total_shares - shares);
            queue.shares -= shares;
            ticket.shares -= shares;
            if ticket.shares == 0 {
                storage::remove_ticket(&env, id);
                queue.head += 1;
            } else {
                storage::set_ticket(&env, id, &ticket);
            }
            WithdrawalFilled {
                id,
                funder: ticket.funder,
                amount,
                shares,
                shares_left: ticket.shares,
            }
            .publish(&env);
        }
        storage::set_queue(&env, &queue);
        queue.shares
    }

    /// Pay an approved dealer on behalf of a farmer. Voucher contract only. Limited by
    /// `available`: funders who asked to leave are served before new loans. Blocked while paused.
    pub fn disburse(env: Env, dealer: Address, amount: i128) {
        storage::bump_instance(&env);
        governance::require_not_paused(&env);
        Self::require_voucher(&env);
        if amount <= 0 {
            panic_with_error!(&env, PoolError::InvalidAmount);
        }
        if amount > Self::available(env.clone()) {
            panic_with_error!(&env, PoolError::InsufficientLiquidity);
        }
        let lent = storage::outstanding(&env) + amount;
        let needed = lent * storage::min_reserve_bps(&env) as i128;
        if storage::reserve(&env) * BPS_DENOMINATOR < needed {
            panic_with_error!(&env, PoolError::ReserveTooSmall);
        }
        token::Client::new(&env, &storage::token(&env)).transfer(
            &env.current_contract_address(),
            &dealer,
            &amount,
        );
        storage::set_liquid(&env, storage::liquid(&env) - amount);
        storage::set_outstanding(&env, storage::outstanding(&env) + amount);
        Disbursed { dealer, amount }.publish(&env);
    }

    /// Book a repayment whose tokens have already been transferred in. Voucher contract only.
    /// The pool checks its own token balance, so an unfunded repayment is rejected.
    pub fn record_repayment(env: Env, principal: i128, interest: i128) {
        storage::bump_instance(&env);
        Self::require_voucher(&env);
        if principal < 0 || interest < 0 || principal + interest == 0 {
            panic_with_error!(&env, PoolError::InvalidAmount);
        }
        let outstanding = storage::outstanding(&env);
        if principal > outstanding {
            panic_with_error!(&env, PoolError::ExceedsOutstanding);
        }
        let liquid = storage::liquid(&env) + principal + interest;
        if Self::token_balance(&env) < liquid + storage::reserve(&env) {
            panic_with_error!(&env, PoolError::RepaymentNotReceived);
        }
        storage::set_liquid(&env, liquid);
        storage::set_outstanding(&env, outstanding - principal);
        Repaid {
            principal,
            interest,
        }
        .publish(&env);
    }

    /// Remove written-off principal from the books. The co-op's reserve pays first, and funders
    /// share only what it cannot cover. Voucher contract only.
    pub fn record_loss(env: Env, principal: i128) {
        storage::bump_instance(&env);
        Self::require_voucher(&env);
        if principal <= 0 {
            panic_with_error!(&env, PoolError::InvalidAmount);
        }
        let outstanding = storage::outstanding(&env);
        if principal > outstanding {
            panic_with_error!(&env, PoolError::ExceedsOutstanding);
        }
        storage::set_outstanding(&env, outstanding - principal);
        LossRecorded { principal }.publish(&env);
        let covered = principal.min(storage::reserve(&env));
        if covered > 0 {
            storage::set_reserve(&env, storage::reserve(&env) - covered);
            storage::set_liquid(&env, storage::liquid(&env) + covered);
            ReserveUsed { amount: covered }.publish(&env);
        }
    }

    /// The co-op puts its own money behind its lending. It earns nothing and absorbs losses
    /// before funders do. Paid by the admin. Returns the new reserve.
    pub fn add_reserve(env: Env, amount: i128) -> i128 {
        storage::bump_instance(&env);
        let admin = governance::admin(&env);
        admin.require_auth();
        if amount <= 0 {
            panic_with_error!(&env, PoolError::InvalidAmount);
        }
        token::Client::new(&env, &storage::token(&env)).transfer(
            &admin,
            env.current_contract_address(),
            &amount,
        );
        let reserve = storage::reserve(&env) + amount;
        storage::set_reserve(&env, reserve);
        ReserveAdded {
            from: admin,
            amount,
        }
        .publish(&env);
        reserve
    }

    /// Take reserve back, only while nothing is lent out. Paid to the admin. Returns what is left.
    pub fn remove_reserve(env: Env, amount: i128) -> i128 {
        storage::bump_instance(&env);
        let admin = governance::admin(&env);
        admin.require_auth();
        let reserve = storage::reserve(&env);
        if amount <= 0 || amount > reserve {
            panic_with_error!(&env, PoolError::InvalidAmount);
        }
        Self::require_nothing_lent(&env);
        storage::set_reserve(&env, reserve - amount);
        token::Client::new(&env, &storage::token(&env)).transfer(
            &env.current_contract_address(),
            &admin,
            &amount,
        );
        ReserveRemoved { to: admin, amount }.publish(&env);
        reserve - amount
    }

    /// Require the reserve to be at least `bps` of all money lent out before lending more.
    /// Can be raised at any time, and lowered only while nothing is lent out.
    pub fn set_min_reserve(env: Env, bps: u32) {
        storage::bump_instance(&env);
        governance::require_admin(&env);
        if bps as i128 > BPS_DENOMINATOR {
            panic_with_error!(&env, PoolError::InvalidAmount);
        }
        if bps < storage::min_reserve_bps(&env) {
            Self::require_nothing_lent(&env);
        }
        storage::set_min_reserve_bps(&env, bps);
        MinReserveChanged { bps }.publish(&env);
    }

    /// The co-op's money that absorbs losses first. Not part of `total_assets`.
    pub fn reserve(env: Env) -> i128 {
        storage::reserve(&env)
    }

    pub fn min_reserve_bps(env: Env) -> u32 {
        storage::min_reserve_bps(&env)
    }

    pub fn total_assets(env: Env) -> i128 {
        Self::liquid(env.clone()) + storage::outstanding(&env)
    }

    /// Liquid funds not owed to the withdrawal queue: what can be lent or withdrawn right now.
    pub fn available(env: Env) -> i128 {
        let reserved = Self::value_of(&env, storage::queue(&env).shares);
        (storage::liquid(&env) - reserved).max(0)
    }

    pub fn withdrawal_queue(env: Env) -> Queue {
        storage::queue(&env)
    }

    /// A waiting withdrawal, or `None` once it is paid or cancelled.
    pub fn withdrawal_ticket(env: Env, id: u64) -> Option<Ticket> {
        storage::ticket(&env, id)
    }

    /// Funders' tokens in the pool, including any owed to the queue but not the reserve. Counts only
    /// booked deposits and repayments, so tokens sent straight to the contract cannot move the share
    /// price.
    pub fn liquid(env: Env) -> i128 {
        storage::liquid(&env)
    }

    pub fn outstanding(env: Env) -> i128 {
        storage::outstanding(&env)
    }

    pub fn total_shares(env: Env) -> i128 {
        storage::total_shares(&env)
    }

    /// Shares `funder` can use. Shares waiting in the withdrawal queue are not included.
    pub fn shares_of(env: Env, funder: Address) -> i128 {
        storage::shares(&env, &funder)
    }

    pub fn token(env: Env) -> Address {
        storage::token(&env)
    }

    pub fn voucher(env: Env) -> Option<Address> {
        env.storage().instance().get(&PoolKey::Voucher)
    }
}

#[contractimpl(contracttrait)]
impl Governance for CreditPool {}

impl CreditPool {
    /// Current value of `shares`, floored.
    fn value_of(env: &Env, shares: i128) -> i128 {
        let total_shares = storage::total_shares(env);
        if total_shares == 0 {
            return 0;
        }
        shares * Self::total_assets(env.clone()) / total_shares
    }

    /// Drop a ticket and unlock its shares. The caller updates the queue totals.
    fn return_ticket(env: &Env, id: u64, ticket: &Ticket) {
        storage::remove_ticket(env, id);
        let owned = storage::shares(env, &ticket.funder);
        storage::set_shares(env, &ticket.funder, owned + ticket.shares);
        WithdrawalReturned {
            id,
            funder: ticket.funder.clone(),
            shares: ticket.shares,
        }
        .publish(env);
    }

    fn require_nothing_lent(env: &Env) {
        if storage::outstanding(env) > 0 {
            panic_with_error!(env, PoolError::MoneyIsLentOut);
        }
    }

    fn token_balance(env: &Env) -> i128 {
        token::Client::new(env, &storage::token(env)).balance(&env.current_contract_address())
    }

    fn require_voucher(env: &Env) {
        match env
            .storage()
            .instance()
            .get::<_, Address>(&PoolKey::Voucher)
        {
            Some(v) => v.require_auth(),
            None => panic_with_error!(env, PoolError::VoucherNotSet),
        }
    }
}

#[cfg(test)]
mod test;
