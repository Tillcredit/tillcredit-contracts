//! Upgrades the exact v0.2.0 code that ran on testnet to this build, halfway through a season,
//! and checks that nobody loses anything. Uses real wasm, so it needs `stellar contract build`
//! first: `cargo test -p harvest-settlement --test upgrade -- --ignored`.

use credit_pool::CreditPoolClient;
use harvest_settlement::{HarvestSettlementClient, LotStatus};
use input_voucher::InputVoucherClient;
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Ledger as _},
    token::{StellarAssetClient, TokenClient},
    Address, Bytes, BytesN, Env,
};
use std::{fs, path::Path};

const USDC: i128 = 10_000_000;

fn wasm(dir: &str, name: &str) -> Vec<u8> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(dir)
        .join(format!("{name}.wasm"));
    fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
#[ignore = "needs `stellar contract build`"]
fn a_season_survives_the_upgrade_from_v0_2_0() {
    const OLD: &str = "tests/fixtures/v0.2.0";
    const NEW: &str = "../../target/wasm32v1-none/release";
    let env = Env::default();
    env.mock_all_auths();
    env.cost_estimate().budget().reset_unlimited();
    env.ledger().set_timestamp(1_800_000_000);
    let gen = || Address::generate(&env);
    let (admin, treasury, funder, dealer, buyer, farmer) =
        (gen(), gen(), gen(), gen(), gen(), gen());
    let token = env.register_stellar_asset_contract_v2(gen()).address();
    let pool_id = env.register(wasm(OLD, "credit_pool").as_slice(), (&admin, &token));
    let voucher_id = env.register(wasm(OLD, "input_voucher").as_slice(), (&admin, &pool_id));
    let settlement_id = env.register(
        wasm(OLD, "harvest_settlement").as_slice(),
        (&admin, &token, &voucher_id, &pool_id, &treasury, &200u32),
    );
    let pool = CreditPoolClient::new(&env, &pool_id);
    let voucher = InputVoucherClient::new(&env, &voucher_id);
    let settlement = HarvestSettlementClient::new(&env, &settlement_id);
    let money = TokenClient::new(&env, &token);
    let mint = StellarAssetClient::new(&env, &token);
    pool.set_voucher(&voucher_id);
    voucher.set_settlement(&settlement_id);
    mint.mint(&funder, &(1_000 * USDC));
    mint.mint(&buyer, &(1_000 * USDC));

    // First half of the season, on v0.2.0.
    pool.deposit(&funder, &(1_000 * USDC));
    voucher.approve_dealer(&dealer);
    let expiry = env.ledger().timestamp() + 120 * 86_400;
    voucher.open_credit(&farmer, &(300 * USDC), &800, &expiry);
    voucher.redeem(
        &farmer,
        &dealer,
        &(250 * USDC),
        &BytesN::from_array(&env, &[1; 32]),
    );
    let lot = settlement.create_lot(&buyer, &symbol_short!("maize"), &4_500_000);
    settlement.record_delivery(&lot, &farmer, &900);
    assert!(
        pool.try_withdrawal_queue().is_err(),
        "fixture is not v0.2.0"
    );
    let line = voucher.credit_line(&farmer);
    let old_lot = settlement.lot(&lot);

    // Announce, wait out the notice, switch.
    let mut ready = 0;
    let hash = |n: &str| {
        env.deployer()
            .upload_contract_wasm(Bytes::from_slice(&env, &wasm(NEW, n)))
    };
    ready = ready.max(pool.schedule_upgrade(&hash("credit_pool")));
    ready = ready.max(voucher.schedule_upgrade(&hash("input_voucher")));
    ready = ready.max(settlement.schedule_upgrade(&hash("harvest_settlement")));
    assert!(
        pool.try_apply_upgrade().is_err(),
        "the notice period was skipped"
    );
    env.ledger().set_timestamp(ready);
    pool.apply_upgrade();
    voucher.apply_upgrade();
    settlement.apply_upgrade();

    // Everything is where it was, and the new parts start empty.
    assert_eq!(voucher.credit_line(&farmer), line);
    assert_eq!(settlement.lot(&lot), old_lot);
    assert_eq!(pool.shares_of(&funder), 1_000 * USDC);
    assert_eq!(pool.total_assets(), 1_000 * USDC);
    assert_eq!(pool.available(), 750 * USDC);
    assert_eq!(pool.withdrawal_queue().tail, 0);
    assert_eq!(voucher.operator(), admin);

    // The funder queues to leave in full, and the harvest pays them out.
    pool.request_withdrawal(&funder, &(1_000 * USDC));
    pool.process_withdrawals(&10);
    assert_eq!(money.balance(&funder), 750 * USDC);
    settlement.pay_lot(&lot, &(405 * USDC));
    settlement.distribute(&lot, &10);
    assert_eq!(settlement.lot(&lot).status, LotStatus::Settled);
    assert_eq!(voucher.debt_of(&farmer), 0);
    assert_eq!(voucher.credit_record(&farmer).debts_cleared, 1);
    pool.process_withdrawals(&10);
    assert_eq!(money.balance(&funder), 1_020 * USDC); // 1,000 plus 20 interest
    assert_eq!(pool.total_shares(), 0);
}
