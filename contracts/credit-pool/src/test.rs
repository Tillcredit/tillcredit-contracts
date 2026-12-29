extern crate std;

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger as _},
    token::{StellarAssetClient, TokenClient},
    Address, Env, Event as _,
};

const USDC: i128 = 10_000_000;

struct Setup<'a> {
    env: Env,
    pool: CreditPoolClient<'a>,
    token: TokenClient<'a>,
    voucher: Address,
    funder: Address,
}

fn setup() -> Setup<'static> {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(issuer);
    let token_id = sac.address();
    let pool_id = env.register(CreditPool, (&admin, &token_id));
    let pool = CreditPoolClient::new(&env, &pool_id);
    let voucher = Address::generate(&env);
    pool.set_voucher(&voucher);
    let funder = Address::generate(&env);
    StellarAssetClient::new(&env, &token_id).mint(&funder, &(10_000 * USDC));
    let token = TokenClient::new(&env, &token_id);
    Setup {
        env,
        pool,
        token,
        voucher,
        funder,
    }
}

/// Book `interest` as pool income the way a real repayment does.
fn earn(s: &Setup, interest: i128) {
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.pool.address, &interest);
    s.pool.record_repayment(&0, &interest);
}

fn gov(code: u32) -> soroban_sdk::Error {
    soroban_sdk::Error::from_contract_error(code)
}

#[test]
fn first_deposit_mints_one_share_per_unit() {
    let s = setup();
    let shares = s.pool.deposit(&s.funder, &(1_000 * USDC));
    assert_eq!(shares, 1_000 * USDC);
    assert_eq!(s.pool.total_shares(), 1_000 * USDC);
    assert_eq!(s.pool.shares_of(&s.funder), 1_000 * USDC);
    assert_eq!(s.pool.liquid(), 1_000 * USDC);
    assert_eq!(s.token.balance(&s.funder), 9_000 * USDC);
}

#[test]
fn deposit_emits_event() {
    let s = setup();
    s.pool.deposit(&s.funder, &(5 * USDC));
    assert_eq!(
        s.env.events().all().filter_by_contract(&s.pool.address),
        [Deposited {
            funder: s.funder.clone(),
            amount: 5 * USDC,
            shares: 5 * USDC,
        }
        .to_xdr(&s.env, &s.pool.address)],
    );
}

#[test]
fn deposit_rejects_zero() {
    let s = setup();
    let r = s.pool.try_deposit(&s.funder, &0);
    assert_eq!(r, Err(Ok(PoolError::InvalidAmount.into())));
}

#[test]
fn set_voucher_only_once() {
    let s = setup();
    let r = s.pool.try_set_voucher(&Address::generate(&s.env));
    assert_eq!(r, Err(Ok(PoolError::VoucherAlreadySet.into())));
}

#[test]
fn disburse_moves_funds_and_tracks_outstanding() {
    let s = setup();
    s.pool.deposit(&s.funder, &(1_000 * USDC));
    let dealer = Address::generate(&s.env);
    s.pool.disburse(&dealer, &(250 * USDC));
    assert_eq!(s.token.balance(&dealer), 250 * USDC);
    assert_eq!(s.pool.outstanding(), 250 * USDC);
    assert_eq!(s.pool.liquid(), 750 * USDC);
    assert_eq!(s.pool.total_assets(), 1_000 * USDC);
}

#[test]
fn disburse_requires_voucher_auth() {
    let s = setup();
    s.pool.deposit(&s.funder, &(100 * USDC));
    let dealer = Address::generate(&s.env);
    s.pool.disburse(&dealer, &USDC);
    let auths = s.env.auths();
    assert_eq!(auths.len(), 1);
    assert_eq!(auths[0].0, s.voucher);
}

#[test]
fn disburse_fails_without_liquidity() {
    let s = setup();
    s.pool.deposit(&s.funder, &(10 * USDC));
    let r = s
        .pool
        .try_disburse(&Address::generate(&s.env), &(11 * USDC));
    assert_eq!(r, Err(Ok(PoolError::InsufficientLiquidity.into())));
}

#[test]
fn repayment_with_interest_raises_share_value() {
    let s = setup();
    s.pool.deposit(&s.funder, &(10_000 * USDC));
    let dealer = Address::generate(&s.env);
    s.pool.disburse(&dealer, &(250 * USDC));
    // Settlement contract transfers 270 back in, then the voucher reports it.
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.pool.address, &(270 * USDC));
    s.pool.record_repayment(&(250 * USDC), &(20 * USDC));
    assert_eq!(s.pool.outstanding(), 0);
    assert_eq!(s.pool.total_assets(), 10_020 * USDC);

    let out = s.pool.withdraw(&s.funder, &(10_000 * USDC));
    assert_eq!(out, 10_020 * USDC);
    assert_eq!(s.pool.total_shares(), 0);
}

#[test]
fn second_depositor_gets_fewer_shares_after_gain() {
    let s = setup();
    s.pool.deposit(&s.funder, &(1_000 * USDC));
    earn(&s, 1_000 * USDC);
    let other = Address::generate(&s.env);
    StellarAssetClient::new(&s.env, &s.token.address).mint(&other, &(100 * USDC));
    let shares = s.pool.deposit(&other, &(100 * USDC));
    assert_eq!(shares, 50 * USDC);
}

#[test]
fn loss_lowers_share_value() {
    let s = setup();
    s.pool.deposit(&s.funder, &(1_000 * USDC));
    s.pool.disburse(&Address::generate(&s.env), &(100 * USDC));
    s.pool.record_loss(&(100 * USDC));
    assert_eq!(s.pool.total_assets(), 900 * USDC);
    let out = s.pool.withdraw(&s.funder, &(1_000 * USDC));
    assert_eq!(out, 900 * USDC);
}

#[test]
fn repayment_cannot_exceed_outstanding() {
    let s = setup();
    let r = s.pool.try_record_repayment(&USDC, &0);
    assert_eq!(r, Err(Ok(PoolError::ExceedsOutstanding.into())));
}

#[test]
fn withdraw_limited_by_liquidity() {
    let s = setup();
    s.pool.deposit(&s.funder, &(100 * USDC));
    s.pool.disburse(&Address::generate(&s.env), &(60 * USDC));
    let r = s.pool.try_withdraw(&s.funder, &(100 * USDC));
    assert_eq!(r, Err(Ok(PoolError::InsufficientLiquidity.into())));
    let out = s.pool.withdraw(&s.funder, &(40 * USDC));
    assert_eq!(out, 40 * USDC);
}

#[test]
fn withdraw_more_than_owned_fails() {
    let s = setup();
    s.pool.deposit(&s.funder, &(10 * USDC));
    let r = s.pool.try_withdraw(&s.funder, &(11 * USDC));
    assert_eq!(r, Err(Ok(PoolError::InsufficientShares.into())));
}

/// Regression: in v0.1.0 a direct transfer moved the share price, which let the first funder
/// round the next funder's shares down to nothing.
#[test]
fn donation_cannot_move_the_share_price() {
    let s = setup();
    let sac = StellarAssetClient::new(&s.env, &s.token.address);
    let attacker = Address::generate(&s.env);
    sac.mint(&attacker, &(5_000 * USDC));
    s.pool.deposit(&attacker, &1);
    s.token
        .transfer(&attacker, &s.pool.address, &(1_000 * USDC));
    assert_eq!(s.pool.total_assets(), 1);

    let shares = s.pool.deposit(&s.funder, &(500 * USDC));
    assert_eq!(shares, 500 * USDC);
    assert_eq!(s.pool.withdraw(&s.funder, &shares), 500 * USDC);
}

#[test]
fn unfunded_repayment_is_rejected() {
    let s = setup();
    s.pool.deposit(&s.funder, &(100 * USDC));
    s.pool.disburse(&Address::generate(&s.env), &(50 * USDC));
    assert_eq!(
        s.pool.try_record_repayment(&(50 * USDC), &0),
        Err(Ok(PoolError::RepaymentNotReceived.into()))
    );
    assert_eq!(s.pool.outstanding(), 50 * USDC);
}

#[test]
fn wiped_out_pool_refuses_deposits() {
    let s = setup();
    s.pool.deposit(&s.funder, &(100 * USDC));
    s.pool.disburse(&Address::generate(&s.env), &(100 * USDC));
    s.pool.record_loss(&(100 * USDC));
    assert_eq!(
        s.pool.try_deposit(&s.funder, &USDC),
        Err(Ok(PoolError::PoolDepleted.into()))
    );
}

#[test]
fn pause_blocks_deposits_and_lending_but_not_withdrawals() {
    let s = setup();
    s.pool.deposit(&s.funder, &(100 * USDC));
    s.pool.pause();
    assert!(s.pool.paused());
    assert_eq!(s.pool.try_deposit(&s.funder, &USDC), Err(Ok(gov(100))));
    assert_eq!(
        s.pool.try_disburse(&Address::generate(&s.env), &USDC),
        Err(Ok(gov(100)))
    );
    assert_eq!(s.pool.withdraw(&s.funder, &(100 * USDC)), 100 * USDC);
    s.pool.unpause();
    s.pool.deposit(&s.funder, &USDC);
}

#[test]
fn admin_transfer_needs_the_new_admin_to_accept() {
    let s = setup();
    let old = s.pool.admin();
    let new = Address::generate(&s.env);
    assert_eq!(s.pool.try_accept_admin(), Err(Ok(gov(101))));
    s.pool.propose_admin(&new);
    assert_eq!(s.env.auths()[0].0, old);
    assert_eq!(s.pool.admin(), old);
    s.pool.accept_admin();
    assert_eq!(s.env.auths()[0].0, new);
    assert_eq!(s.pool.admin(), new);
    assert_eq!(s.pool.pending_admin(), None);
}

#[test]
fn admin_calls_fail_without_the_admin_signature() {
    let s = setup();
    s.env.set_auths(&[]);
    assert!(s.pool.try_pause().is_err());
    assert!(s
        .pool
        .try_propose_admin(&Address::generate(&s.env))
        .is_err());
    assert!(s
        .pool
        .try_schedule_upgrade(&BytesN::from_array(&s.env, &[1; 32]))
        .is_err());
    assert!(!s.pool.paused());
}

#[test]
fn upgrade_waits_for_the_timelock() {
    let s = setup();
    let hash = BytesN::from_array(&s.env, &[9; 32]);
    assert_eq!(s.pool.try_apply_upgrade(), Err(Ok(gov(102))));
    let ready_at = s.pool.schedule_upgrade(&hash);
    assert_eq!(
        ready_at,
        s.env.ledger().timestamp() + tillcredit_governance::UPGRADE_DELAY
    );
    s.env.ledger().set_timestamp(ready_at - 1);
    assert_eq!(s.pool.try_apply_upgrade(), Err(Ok(gov(103))));
    // Past the delay the only thing left to stop it is that this hash was never uploaded.
    s.env.ledger().set_timestamp(ready_at);
    let r = s.pool.try_apply_upgrade();
    assert!(r.is_err() && r != Err(Ok(gov(103))));
    s.pool.cancel_upgrade();
    assert_eq!(s.pool.pending_upgrade(), None);
}

mod properties;
mod queue;
mod reserve;
