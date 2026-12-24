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
use events::{Deposited, Disbursed, LossRecorded, Repaid, Withdrawn};
use storage::PoolKey;
use tillcredit_governance::{self as governance, Governance, PendingUpgrade};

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

    /// Burn `shares` and pay out their current value. Limited by liquid funds. Never paused:
    /// funders can always leave with what is free.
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
        if amount > Self::liquid(env.clone()) {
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

    /// Pay an approved dealer on behalf of a farmer. Voucher contract only.
    /// Blocked while paused.
    pub fn disburse(env: Env, dealer: Address, amount: i128) {
        storage::bump_instance(&env);
        governance::require_not_paused(&env);
        Self::require_voucher(&env);
        if amount <= 0 {
            panic_with_error!(&env, PoolError::InvalidAmount);
        }
        if amount > Self::liquid(env.clone()) {
            panic_with_error!(&env, PoolError::InsufficientLiquidity);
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
        if Self::token_balance(&env) < liquid {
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

    /// Remove written-off principal from the books. Voucher contract only.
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
    }

    pub fn total_assets(env: Env) -> i128 {
        Self::liquid(env.clone()) + storage::outstanding(&env)
    }

    /// Funds free to lend or withdraw. Counts only booked deposits and repayments, so tokens
    /// sent straight to the contract cannot move the share price.
    pub fn liquid(env: Env) -> i128 {
        storage::liquid(&env)
    }

    pub fn outstanding(env: Env) -> i128 {
        storage::outstanding(&env)
    }

    pub fn total_shares(env: Env) -> i128 {
        storage::total_shares(&env)
    }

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
