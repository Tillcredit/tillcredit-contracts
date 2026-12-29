extern crate std;

use super::*;
use credit_pool::{CreditPool, CreditPoolClient as PoolClient};
use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger as _},
    token::{StellarAssetClient, TokenClient},
    Address, BytesN, Env, Event as _,
};

const USDC: i128 = 10_000_000;
const DAY: u64 = 86_400;

struct Setup<'a> {
    env: Env,
    voucher: InputVoucherClient<'a>,
    pool: PoolClient<'a>,
    token: TokenClient<'a>,
    settlement: Address,
    dealer: Address,
    farmer: Address,
}

fn setup() -> Setup<'static> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_800_000_000);
    let admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(Address::generate(&env));
    let token_id = sac.address();

    let pool_id = env.register(CreditPool, (&admin, &token_id));
    let pool = PoolClient::new(&env, &pool_id);
    let voucher_id = env.register(InputVoucher, (&admin, &pool_id));
    let voucher = InputVoucherClient::new(&env, &voucher_id);
    pool.set_voucher(&voucher_id);
    let settlement = Address::generate(&env);
    voucher.set_settlement(&settlement);

    let funder = Address::generate(&env);
    StellarAssetClient::new(&env, &token_id).mint(&funder, &(10_000 * USDC));
    pool.deposit(&funder, &(10_000 * USDC));

    let dealer = Address::generate(&env);
    voucher.approve_dealer(&dealer);
    let farmer = Address::generate(&env);
    let token = TokenClient::new(&env, &token_id);
    Setup {
        env,
        voucher,
        pool,
        token,
        settlement,
        dealer,
        farmer,
    }
}

fn invoice(env: &Env) -> BytesN<32> {
    BytesN::from_array(env, &[7u8; 32])
}

fn open_default(s: &Setup) {
    let exp = s.env.ledger().timestamp() + 120 * DAY;
    s.voucher.open_credit(&s.farmer, &(300 * USDC), &800, &exp);
}

#[test]
fn approve_and_revoke_dealer() {
    let s = setup();
    assert!(s.voucher.is_dealer(&s.dealer));
    s.voucher.revoke_dealer(&s.dealer);
    assert!(!s.voucher.is_dealer(&s.dealer));
}

#[test]
fn open_credit_stores_line() {
    let s = setup();
    open_default(&s);
    let line = s.voucher.credit_line(&s.farmer).expect("line");
    assert_eq!(line.limit, 300 * USDC);
    assert_eq!(line.drawn, 0);
    assert_eq!(line.interest_bps, 800);
    assert_eq!(s.voucher.debt_of(&s.farmer), 0);
}

#[test]
fn open_credit_validates_inputs() {
    let s = setup();
    let now = s.env.ledger().timestamp();
    assert_eq!(
        s.voucher.try_open_credit(&s.farmer, &0, &800, &(now + DAY)),
        Err(Ok(VoucherError::InvalidAmount.into()))
    );
    assert_eq!(
        s.voucher
            .try_open_credit(&s.farmer, &USDC, &5_001, &(now + DAY)),
        Err(Ok(VoucherError::RateTooHigh.into()))
    );
    assert_eq!(
        s.voucher.try_open_credit(&s.farmer, &USDC, &800, &now),
        Err(Ok(VoucherError::InvalidExpiry.into()))
    );
}

#[test]
fn redeem_pays_dealer_and_books_debt() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(250 * USDC), &invoice(&s.env));
    assert_eq!(s.token.balance(&s.dealer), 250 * USDC);
    assert_eq!(s.pool.outstanding(), 250 * USDC);
    // 8% fee on 250 = 20
    assert_eq!(s.voucher.debt_of(&s.farmer), 270 * USDC);
    let line = s.voucher.credit_line(&s.farmer).expect("line");
    assert_eq!(line.drawn, 250 * USDC);
    assert_eq!(line.interest, 20 * USDC);
}

#[test]
fn redeem_emits_event() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(10 * USDC), &invoice(&s.env));
    let evs = s.env.events().all().filter_by_contract(&s.voucher.address);
    assert_eq!(
        evs,
        [Redeemed {
            farmer: s.farmer.clone(),
            dealer: s.dealer.clone(),
            amount: 10 * USDC,
            fee: 8_000_000,
            invoice: invoice(&s.env),
        }
        .to_xdr(&s.env, &s.voucher.address)]
    );
}

#[test]
fn redeem_rejects_unapproved_dealer() {
    let s = setup();
    open_default(&s);
    let stranger = Address::generate(&s.env);
    assert_eq!(
        s.voucher
            .try_redeem(&s.farmer, &stranger, &USDC, &invoice(&s.env)),
        Err(Ok(VoucherError::DealerNotApproved.into()))
    );
}

#[test]
fn redeem_rejects_over_limit() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(200 * USDC), &invoice(&s.env));
    assert_eq!(
        s.voucher
            .try_redeem(&s.farmer, &s.dealer, &(101 * USDC), &invoice(&s.env)),
        Err(Ok(VoucherError::LimitExceeded.into()))
    );
}

#[test]
fn redeem_rejects_after_expiry() {
    let s = setup();
    open_default(&s);
    s.env
        .ledger()
        .set_timestamp(s.env.ledger().timestamp() + 121 * DAY);
    assert_eq!(
        s.voucher
            .try_redeem(&s.farmer, &s.dealer, &USDC, &invoice(&s.env)),
        Err(Ok(VoucherError::CreditExpired.into()))
    );
}

#[test]
fn redeem_without_line_fails() {
    let s = setup();
    assert_eq!(
        s.voucher
            .try_redeem(&s.farmer, &s.dealer, &USDC, &invoice(&s.env)),
        Err(Ok(VoucherError::NoCreditLine.into()))
    );
}

#[test]
fn repayment_pays_interest_first() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(250 * USDC), &invoice(&s.env));
    // Settlement sends tokens to the pool, then reports.
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.pool.address, &(30 * USDC));
    s.voucher.apply_repayment(&s.farmer, &(30 * USDC));
    let line = s.voucher.credit_line(&s.farmer).expect("line");
    assert_eq!(line.interest, 0);
    assert_eq!(line.principal, 240 * USDC);
    assert_eq!(s.pool.outstanding(), 240 * USDC);
}

#[test]
fn full_repayment_grows_pool() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(250 * USDC), &invoice(&s.env));
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.pool.address, &(270 * USDC));
    s.voucher.apply_repayment(&s.farmer, &(270 * USDC));
    assert_eq!(s.voucher.debt_of(&s.farmer), 0);
    assert_eq!(s.pool.total_assets(), 10_020 * USDC);
}

#[test]
fn repayment_requires_settlement_auth() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(10 * USDC), &invoice(&s.env));
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.pool.address, &USDC);
    s.voucher.apply_repayment(&s.farmer, &USDC);
    let auths = s.env.auths();
    assert_eq!(auths[0].0, s.settlement);
}

#[test]
fn repayment_cannot_exceed_debt() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(10 * USDC), &invoice(&s.env));
    assert_eq!(
        s.voucher.try_apply_repayment(&s.farmer, &(11 * USDC)),
        Err(Ok(VoucherError::RepaymentExceedsDebt.into()))
    );
}

#[test]
fn cannot_reopen_with_debt() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(10 * USDC), &invoice(&s.env));
    let exp = s.env.ledger().timestamp() + DAY;
    assert_eq!(
        s.voucher.try_open_credit(&s.farmer, &USDC, &0, &exp),
        Err(Ok(VoucherError::OutstandingDebt.into()))
    );
}

#[test]
fn write_off_records_pool_loss() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(100 * USDC), &invoice(&s.env));
    s.env
        .ledger()
        .set_timestamp(s.voucher.due_at(&s.farmer).unwrap() + 1);
    let lost = s.voucher.write_off(&s.farmer);
    assert_eq!(lost, 100 * USDC);
    assert_eq!(s.voucher.debt_of(&s.farmer), 0);
    assert_eq!(s.pool.outstanding(), 0);
    assert_eq!(s.pool.total_assets(), 9_900 * USDC);
    // A fresh season can now open.
    let exp = s.env.ledger().timestamp() + DAY;
    s.voucher.open_credit(&s.farmer, &USDC, &0, &exp);
}

#[test]
fn farmer_can_repay_early_from_a_wallet() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(250 * USDC), &invoice(&s.env));
    // The dealer helps out with part, the farmer clears the rest.
    s.token.transfer(&s.dealer, &s.farmer, &(200 * USDC));
    assert_eq!(
        s.voucher.repay(&s.dealer, &s.farmer, &(50 * USDC)),
        220 * USDC
    );
    assert_eq!(s.env.auths()[0].0, s.dealer);
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.farmer, &(20 * USDC));
    assert_eq!(s.voucher.repay(&s.farmer, &s.farmer, &(220 * USDC)), 0);
    assert_eq!(s.pool.outstanding(), 0);
    assert_eq!(s.pool.total_assets(), 10_020 * USDC);
}

#[test]
fn overpaying_takes_nothing() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(10 * USDC), &invoice(&s.env));
    let before = s.token.balance(&s.dealer);
    assert_eq!(
        s.voucher.try_repay(&s.dealer, &s.farmer, &(11 * USDC)),
        Err(Ok(VoucherError::RepaymentExceedsDebt.into()))
    );
    assert_eq!(
        s.voucher.try_repay(&s.dealer, &s.farmer, &0),
        Err(Ok(VoucherError::InvalidAmount.into()))
    );
    assert_eq!(s.token.balance(&s.dealer), before);
}

#[test]
fn credit_record_builds_up_over_seasons() {
    let s = setup();
    assert_eq!(s.voucher.credit_record(&s.farmer), CreditRecord::default());

    // Season 1: borrow 100, owe 108, repay in full.
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(100 * USDC), &invoice(&s.env));
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.farmer, &(8 * USDC));
    s.token.transfer(&s.dealer, &s.farmer, &(100 * USDC));
    s.voucher.repay(&s.farmer, &s.farmer, &(108 * USDC));

    // Season 2: borrow 50 and default.
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(50 * USDC), &invoice(&s.env));
    s.env
        .ledger()
        .set_timestamp(s.voucher.due_at(&s.farmer).unwrap() + 1);
    s.voucher.write_off(&s.farmer);

    assert_eq!(
        s.voucher.credit_record(&s.farmer),
        CreditRecord {
            lines_opened: 2,
            debts_cleared: 1,
            defaults: 1,
            borrowed: 150 * USDC,
            repaid: 108 * USDC,
            written_off: 50 * USDC,
        }
    );
}

#[test]
fn pause_blocks_new_credit_but_not_repayment() {
    let s = setup();
    open_default(&s);
    s.voucher
        .redeem(&s.farmer, &s.dealer, &(10 * USDC), &invoice(&s.env));
    s.voucher.pause();
    let paused = soroban_sdk::Error::from_contract_error(100);
    assert_eq!(
        s.voucher
            .try_redeem(&s.farmer, &s.dealer, &USDC, &invoice(&s.env)),
        Err(Ok(paused))
    );
    let exp = s.env.ledger().timestamp() + DAY;
    assert_eq!(
        s.voucher
            .try_open_credit(&Address::generate(&s.env), &USDC, &0, &exp),
        Err(Ok(paused))
    );
    s.voucher.repay(&s.dealer, &s.farmer, &(5 * USDC));
}

mod safeguards;
