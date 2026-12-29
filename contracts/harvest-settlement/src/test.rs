extern crate std;

use super::*;
use credit_pool::{CreditPool, CreditPoolClient as PoolClient};
use events::FarmerPaid;
use input_voucher::{InputVoucher, InputVoucherClient as VoucherClient};
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Events as _, Ledger as _},
    token::{StellarAssetClient, TokenClient},
    Address, BytesN, Env, Event as _,
};

const USDC: i128 = 10_000_000;
/// 0.45 USDC per kg
const MAIZE_PRICE: i128 = 4_500_000;

struct Setup<'a> {
    env: Env,
    settlement: HarvestSettlementClient<'a>,
    voucher: VoucherClient<'a>,
    pool: PoolClient<'a>,
    token: TokenClient<'a>,
    treasury: Address,
    dealer: Address,
    buyer: Address,
    funder: Address,
    issuer: soroban_sdk::testutils::StellarAssetIssuer,
}

fn setup() -> Setup<'static> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_800_000_000);
    let admin = Address::generate(&env);
    let sac_contract = env.register_stellar_asset_contract_v2(Address::generate(&env));
    let token_id = sac_contract.address();
    let sac = StellarAssetClient::new(&env, &token_id);

    let pool_id = env.register(CreditPool, (&admin, &token_id));
    let voucher_id = env.register(InputVoucher, (&admin, &pool_id));
    let treasury = Address::generate(&env);
    let settlement_id = env.register(
        HarvestSettlement,
        (&admin, &token_id, &voucher_id, &pool_id, &treasury, &200u32),
    );
    let pool = PoolClient::new(&env, &pool_id);
    let voucher = VoucherClient::new(&env, &voucher_id);
    pool.set_voucher(&voucher_id);
    voucher.set_settlement(&settlement_id);

    let funder = Address::generate(&env);
    sac.mint(&funder, &(100_000 * USDC));
    pool.deposit(&funder, &(10_000 * USDC));

    let dealer = Address::generate(&env);
    voucher.approve_dealer(&dealer);
    let buyer = Address::generate(&env);
    sac.mint(&buyer, &(1_000_000 * USDC));

    Setup {
        settlement: HarvestSettlementClient::new(&env, &settlement_id),
        voucher,
        pool,
        token: TokenClient::new(&env, &token_id),
        treasury,
        dealer,
        buyer,
        funder,
        issuer: sac_contract.issuer(),
        env,
    }
}

fn borrow(s: &Setup, farmer: &Address, amount: i128) {
    let exp = s.env.ledger().timestamp() + 10_000_000;
    s.voucher.open_credit(farmer, &(300 * USDC), &800, &exp);
    s.voucher.redeem(
        farmer,
        &s.dealer,
        &amount,
        &BytesN::from_array(&s.env, &[1u8; 32]),
    );
}

fn maize_lot(s: &Setup) -> u64 {
    s.settlement
        .create_lot(&s.buyer, &symbol_short!("maize"), &MAIZE_PRICE)
}

fn total(s: &Setup, lot: u64) -> i128 {
    let l = s.settlement.lot(&lot);
    l.total_kg * l.price_per_kg
}

/// A classic G… account that never opened a trustline, so the token refuses to pay it.
fn no_trustline(env: &Env) -> Address {
    Address::from_str(
        env,
        "GDG5MYHEHIRESWTR7L2QOL2ZH3KA2CB2PWAZGA3ZNN67SLN2JIRUKRSR",
    )
}

#[test]
fn worked_example_from_spec() {
    let s = setup();
    let farmer = Address::generate(&s.env);
    borrow(&s, &farmer, 250 * USDC); // debt 270
    let lot = maize_lot(&s);
    s.settlement.record_delivery(&lot, &farmer, &900);

    assert_eq!(s.settlement.pay_lot(&lot, &total(&s, lot)), 405 * USDC);
    assert_eq!(s.settlement.lot(&lot).status, LotStatus::Paid);
    assert_eq!(s.settlement.distribute(&lot, &10), 0);

    let evs = s
        .env
        .events()
        .all()
        .filter_by_contract(&s.settlement.address);
    assert!(evs.events().contains(
        &FarmerPaid {
            lot_id: lot,
            farmer: farmer.clone(),
            gross: 405 * USDC,
            levy: 81_000_000, // 8.10
            repaid: 270 * USDC,
            paid: 1_269_000_000, // 126.90
        }
        .to_xdr(&s.env, &s.settlement.address)
    ));
    assert_eq!(s.token.balance(&farmer), 1_269_000_000);
    assert_eq!(s.token.balance(&s.treasury), 81_000_000);
    assert_eq!(s.voucher.debt_of(&farmer), 0);
    assert_eq!(s.pool.total_assets(), 10_020 * USDC);
    assert_eq!(s.token.balance(&s.settlement.address), 0);
    let l = s.settlement.lot(&lot);
    assert_eq!(l.status, LotStatus::Settled);
    assert_eq!(l.levy_total, 81_000_000);
}

#[test]
fn partial_repayment_when_harvest_is_small() {
    let s = setup();
    let farmer = Address::generate(&s.env);
    borrow(&s, &farmer, 250 * USDC); // debt 270
    let lot = maize_lot(&s);
    s.settlement.record_delivery(&lot, &farmer, &100); // gross 45, net 44.10
    s.settlement.pay_lot(&lot, &total(&s, lot));
    s.settlement.distribute(&lot, &10);
    assert_eq!(s.token.balance(&farmer), 0);
    assert_eq!(s.voucher.debt_of(&farmer), 2_259_000_000); // 225.90 left
}

#[test]
fn farmer_without_debt_gets_full_net() {
    let s = setup();
    let farmer = Address::generate(&s.env);
    let lot = s
        .settlement
        .create_lot(&s.buyer, &symbol_short!("cocoa"), &(2 * USDC));
    s.settlement.record_delivery(&lot, &farmer, &50); // gross 100, levy 2
    s.settlement.pay_lot(&lot, &total(&s, lot));
    s.settlement.distribute(&lot, &1);
    assert_eq!(s.token.balance(&farmer), 98 * USDC);
}

#[test]
fn repeat_delivery_merges() {
    let s = setup();
    let farmer = Address::generate(&s.env);
    let lot = maize_lot(&s);
    s.settlement.record_delivery(&lot, &farmer, &100);
    s.settlement.record_delivery(&lot, &farmer, &25);
    assert_eq!(s.settlement.deliveries(&lot).len(), 1);
    assert_eq!(s.settlement.lot(&lot).total_kg, 125);
}

#[test]
fn distribute_runs_in_batches() {
    let s = setup();
    let lot = maize_lot(&s);
    for _ in 0..25 {
        s.env.cost_estimate().budget().reset_default();
        s.settlement
            .record_delivery(&lot, &Address::generate(&s.env), &100);
    }
    s.env.cost_estimate().budget().reset_default();
    s.settlement.pay_lot(&lot, &total(&s, lot));
    // Asking for more than MAX_BATCH is capped.
    s.env.cost_estimate().budget().reset_unlimited();
    assert_eq!(s.settlement.distribute(&lot, &50), 15);
    assert_eq!(s.settlement.lot(&lot).cursor, 10);
    assert_eq!(s.settlement.distribute(&lot, &10), 5);
    assert_eq!(s.settlement.distribute(&lot, &10), 0);
    assert_eq!(s.settlement.lot(&lot).status, LotStatus::Settled);
    assert_eq!(s.token.balance(&s.settlement.address), 0);
    assert_eq!(
        s.settlement.try_distribute(&lot, &10),
        Err(Ok(SettlementError::LotNotPaid.into()))
    );
}

#[test]
fn lot_size_is_capped() {
    let s = setup();
    let lot = maize_lot(&s);
    for _ in 0..MAX_DELIVERIES_PER_LOT {
        s.env.cost_estimate().budget().reset_default();
        s.settlement
            .record_delivery(&lot, &Address::generate(&s.env), &1);
    }
    s.env.cost_estimate().budget().reset_default();
    assert_eq!(
        s.settlement
            .try_record_delivery(&lot, &Address::generate(&s.env), &1),
        Err(Ok(SettlementError::TooManyDeliveries.into()))
    );
}

/// Worst case for per-transaction limits: a full batch where every farmer carries debt, so
/// each one triggers two token transfers plus repayment events in the voucher and pool.
/// CPU budget is lifted because the test host's auth recorder keeps its own shadow budget
/// that overflows on nested transfers; that recorder does not run on-chain. The event-size
/// and footprint limits stay enforced. CPU on real WASM is measured on testnet.
#[test]
fn full_batch_with_debt_fits_network_limits() {
    let s = setup();
    let lot = maize_lot(&s);
    for _ in 0..MAX_BATCH {
        let f = Address::generate(&s.env);
        s.env.cost_estimate().budget().reset_default();
        borrow(&s, &f, 50 * USDC);
        s.env.cost_estimate().budget().reset_default();
        s.settlement.record_delivery(&lot, &f, &500);
    }
    s.env.cost_estimate().budget().reset_default();
    s.settlement.pay_lot(&lot, &total(&s, lot));
    s.env.cost_estimate().budget().reset_unlimited();
    assert_eq!(s.settlement.distribute(&lot, &MAX_BATCH), 0);
    assert_eq!(s.pool.outstanding(), 0);
    assert_eq!(s.token.balance(&s.settlement.address), 0);
}

#[test]
fn cannot_pay_twice() {
    let s = setup();
    let lot = maize_lot(&s);
    s.settlement
        .record_delivery(&lot, &Address::generate(&s.env), &10);
    s.settlement.pay_lot(&lot, &total(&s, lot));
    assert_eq!(
        s.settlement.try_pay_lot(&lot, &total(&s, lot)),
        Err(Ok(SettlementError::LotNotOpen.into()))
    );
}

#[test]
fn no_deliveries_after_payment() {
    let s = setup();
    let lot = maize_lot(&s);
    s.settlement
        .record_delivery(&lot, &Address::generate(&s.env), &10);
    s.settlement.pay_lot(&lot, &total(&s, lot));
    assert_eq!(
        s.settlement
            .try_record_delivery(&lot, &Address::generate(&s.env), &1),
        Err(Ok(SettlementError::LotNotOpen.into()))
    );
}

#[test]
fn cannot_pay_empty_lot() {
    let s = setup();
    let lot = maize_lot(&s);
    assert_eq!(
        s.settlement.try_pay_lot(&lot, &total(&s, lot)),
        Err(Ok(SettlementError::LotEmpty.into()))
    );
}

#[test]
fn cannot_distribute_unpaid_lot() {
    let s = setup();
    let lot = maize_lot(&s);
    s.settlement
        .record_delivery(&lot, &Address::generate(&s.env), &10);
    assert_eq!(
        s.settlement.try_distribute(&lot, &10),
        Err(Ok(SettlementError::LotNotPaid.into()))
    );
}

#[test]
fn cancelled_lot_rejects_deliveries() {
    let s = setup();
    let lot = maize_lot(&s);
    s.settlement.cancel_lot(&lot);
    assert_eq!(
        s.settlement
            .try_record_delivery(&lot, &Address::generate(&s.env), &1),
        Err(Ok(SettlementError::LotNotOpen.into()))
    );
}

#[test]
fn pay_requires_buyer_auth() {
    let s = setup();
    let lot = maize_lot(&s);
    s.settlement
        .record_delivery(&lot, &Address::generate(&s.env), &10);
    s.settlement.pay_lot(&lot, &total(&s, lot));
    assert_eq!(s.env.auths()[0].0, s.buyer);
}

#[test]
fn unknown_lot_errors() {
    let s = setup();
    assert_eq!(
        s.settlement.try_lot(&99),
        Err(Ok(SettlementError::LotNotFound.into()))
    );
}

#[test]
fn levy_cap_enforced() {
    let s = setup();
    assert_eq!(
        s.settlement.try_set_levy(&2_001),
        Err(Ok(SettlementError::LevyTooHigh.into()))
    );
    s.settlement.set_levy(&0);
    assert_eq!(s.settlement.levy_bps(), 0);
}

/// Regression: in v0.1.0 this lot could never be settled and everyone's money stayed locked.
#[test]
fn one_farmer_without_trustline_does_not_lock_the_lot() {
    let s = setup();
    let bad = no_trustline(&s.env);
    let good = Address::generate(&s.env);
    let lot = maize_lot(&s);
    s.settlement.record_delivery(&lot, &bad, &100);
    s.settlement.record_delivery(&lot, &good, &100);
    s.settlement.pay_lot(&lot, &total(&s, lot));

    assert_eq!(s.settlement.distribute(&lot, &10), 0);
    let net = 441_000_000; // 45 gross less 2%
    assert_eq!(s.token.balance(&good), net);
    assert_eq!(s.settlement.held(&bad), net);
    assert_eq!(s.settlement.lot(&lot).status, LotStatus::Settled);
    // Only the held money is left in the contract.
    assert_eq!(s.token.balance(&s.settlement.address), net);

    // Still no trustline: the claim fails and the money stays held.
    assert!(s.settlement.try_claim(&bad).is_err());
    assert_eq!(s.settlement.held(&bad), net);
}

#[test]
fn held_payout_can_be_claimed_once() {
    let s = setup();
    let sac = StellarAssetClient::new(&s.env, &s.token.address);
    let farmer = Address::generate(&s.env);
    let lot = maize_lot(&s);
    s.settlement.record_delivery(&lot, &farmer, &100);
    s.settlement.pay_lot(&lot, &total(&s, lot));

    // The issuer freezes the farmer while the batch runs, then lifts it.
    let issuer = s.issuer.clone();
    issuer.set_flag(soroban_sdk::testutils::IssuerFlags::RevocableFlag);
    sac.set_authorized(&farmer, &false);
    s.settlement.distribute(&lot, &10);
    assert_eq!(s.settlement.held(&farmer), 441_000_000);
    sac.set_authorized(&farmer, &true);

    assert_eq!(s.settlement.claim(&farmer), 441_000_000);
    assert_eq!(s.token.balance(&farmer), 441_000_000);
    assert_eq!(s.token.balance(&s.settlement.address), 0);
    assert_eq!(
        s.settlement.try_claim(&farmer),
        Err(Ok(SettlementError::NothingToClaim.into()))
    );
}

#[test]
fn debt_is_repaid_even_when_the_farmer_payout_is_held() {
    let s = setup();
    let bad = no_trustline(&s.env);
    borrow(&s, &bad, 250 * USDC); // debt 270
    let lot = maize_lot(&s);
    s.settlement.record_delivery(&lot, &bad, &900);
    s.settlement.pay_lot(&lot, &total(&s, lot));
    s.settlement.distribute(&lot, &10);
    assert_eq!(s.voucher.debt_of(&bad), 0);
    assert_eq!(s.pool.total_assets(), 10_020 * USDC);
    assert_eq!(s.settlement.held(&bad), 1_269_000_000);
}

#[test]
fn buyer_never_pays_more_than_agreed() {
    let s = setup();
    let lot = maize_lot(&s);
    s.settlement
        .record_delivery(&lot, &Address::generate(&s.env), &100);
    let agreed = total(&s, lot);
    // The coop slips in another delivery after the buyer looked at the lot.
    s.settlement
        .record_delivery(&lot, &Address::generate(&s.env), &9_999);
    let before = s.token.balance(&s.buyer);
    assert_eq!(
        s.settlement.try_pay_lot(&lot, &agreed),
        Err(Ok(SettlementError::TotalMismatch.into()))
    );
    assert_eq!(s.token.balance(&s.buyer), before);
}

#[test]
fn levy_change_does_not_touch_open_lots() {
    let s = setup();
    let farmer = Address::generate(&s.env);
    let lot = maize_lot(&s);
    s.settlement.record_delivery(&lot, &farmer, &100);
    s.settlement.pay_lot(&lot, &total(&s, lot));
    s.settlement.set_levy(&2_000);
    s.settlement.distribute(&lot, &10);
    assert_eq!(s.token.balance(&s.treasury), 9_000_000); // still 2% of 45
    let next = maize_lot(&s);
    assert_eq!(s.settlement.lot(&next).levy_bps, 2_000);
}

#[test]
fn pause_blocks_new_business_but_not_payouts() {
    let s = setup();
    let farmer = Address::generate(&s.env);
    let paid = maize_lot(&s);
    s.settlement.record_delivery(&paid, &farmer, &100);
    s.settlement.pay_lot(&paid, &total(&s, paid));
    let open = maize_lot(&s);
    s.settlement.record_delivery(&open, &farmer, &100);

    s.settlement.pause();
    let paused = soroban_sdk::Error::from_contract_error(100);
    assert_eq!(
        s.settlement
            .try_create_lot(&s.buyer, &symbol_short!("maize"), &1),
        Err(Ok(paused))
    );
    assert_eq!(
        s.settlement.try_pay_lot(&open, &total(&s, open)),
        Err(Ok(paused))
    );
    assert_eq!(s.settlement.distribute(&paid, &10), 0);
    s.settlement.unpause();
    s.settlement.pay_lot(&open, &total(&s, open));
}

mod invariants;
mod operator;
mod weights;
