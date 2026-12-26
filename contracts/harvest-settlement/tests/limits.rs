//! Measures the heaviest `distribute` call against Stellar's per-transaction limits, using the
//! real wasm: a full 200-farmer lot where every farmer in the batch is in debt.
//! `cargo test -p harvest-settlement --test limits -- --ignored --nocapture` prints the table.

use credit_pool::CreditPoolClient;
use harvest_settlement::{HarvestSettlementClient, LotStatus, MAX_BATCH, MAX_DELIVERIES_PER_LOT};
use input_voucher::InputVoucherClient;
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, IssuerFlags, Ledger as _},
    token::StellarAssetClient,
    Address, BytesN, Env,
};
use std::{fs, path::Path};

const USDC: i128 = 10_000_000;

fn wasm(name: &str) -> Vec<u8> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/wasm32v1-none/release")
        .join(format!("{name}.wasm"));
    fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// Testnet limits per transaction, read with `stellar network settings` on 26 December 2026.
const MAX_INSTRUCTIONS: i64 = 400_000_000;
const MAX_WRITE_ENTRIES: u32 = 200;
const MAX_WRITE_BYTES: u32 = 132_096;
const MAX_EVENT_BYTES: u32 = 16_384;
const MAX_FOOTPRINT: u32 = 400;

/// Pays out a full lot whose last 16 farmers are in debt, in final batches of 1, 5 and 10, so
/// the batch of 10 also closes the lot. With `held`, those farmers cannot receive the token.
fn settle(held: bool) {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_800_000_000);
    let gen = || Address::generate(&env);
    let (admin, funder, dealer, buyer) = (gen(), gen(), gen(), gen());
    let asset = env.register_stellar_asset_contract_v2(gen());
    asset.issuer().set_flag(IssuerFlags::RevocableFlag);
    let token = asset.address();
    let pool_id = env.register(wasm("credit_pool").as_slice(), (&admin, &token));
    let voucher_id = env.register(wasm("input_voucher").as_slice(), (&admin, &pool_id));
    let settlement_id = env.register(
        wasm("harvest_settlement").as_slice(),
        (&admin, &token, &voucher_id, &pool_id, &gen(), &200u32),
    );
    let pool = CreditPoolClient::new(&env, &pool_id);
    let voucher = InputVoucherClient::new(&env, &voucher_id);
    let settlement = HarvestSettlementClient::new(&env, &settlement_id);
    pool.set_voucher(&voucher_id);
    voucher.set_settlement(&settlement_id);
    let mint = StellarAssetClient::new(&env, &token);
    mint.mint(&funder, &(100_000 * USDC));
    mint.mint(&buyer, &(1_000_000 * USDC));
    pool.deposit(&funder, &(100_000 * USDC));
    voucher.approve_dealer(&dealer);

    let sizes = [1, 5, MAX_BATCH];
    let clean = MAX_DELIVERIES_PER_LOT - sizes.iter().sum::<u32>();
    let lot = settlement.create_lot(&buyer, &symbol_short!("maize"), &4_500_000);
    let expiry = env.ledger().timestamp() + 1_000_000;
    for i in 0..MAX_DELIVERIES_PER_LOT {
        env.cost_estimate().budget().reset_unlimited();
        let farmer = gen();
        if i >= clean {
            voucher.open_credit(&farmer, &(300 * USDC), &800, &expiry);
            voucher.redeem(
                &farmer,
                &dealer,
                &(250 * USDC),
                &BytesN::from_array(&env, &[1; 32]),
            );
            if held {
                mint.set_authorized(&farmer, &false);
            }
        }
        settlement.record_delivery(&lot, &farmer, &900);
    }
    env.cost_estimate().budget().reset_unlimited();
    let l = settlement.lot(&lot);
    settlement.pay_lot(&lot, &(l.total_kg * l.price_per_kg));
    let mut left = clean;
    while left > 0 {
        env.cost_estimate().budget().reset_unlimited();
        let n = left.min(MAX_BATCH);
        settlement.distribute(&lot, &n);
        left -= n;
    }

    for n in sizes {
        env.cost_estimate().budget().reset_unlimited();
        settlement.distribute(&lot, &n);
        let r = env.cost_estimate().resources();
        let footprint = r.disk_read_entries + r.memory_read_entries + r.write_entries;
        println!(
            "held={held} batch={n}: instructions {} memory {} footprint {footprint} write_entries {} write_bytes {} event_bytes {}",
            r.instructions, r.mem_bytes, r.write_entries, r.write_bytes, r.contract_events_size_bytes
        );
        // Events are the tightest limit. Keep a quarter of it free; the rest is far away.
        assert!(r.contract_events_size_bytes <= MAX_EVENT_BYTES / 4 * 3);
        assert!(r.instructions <= MAX_INSTRUCTIONS / 2);
        assert!(r.write_entries <= MAX_WRITE_ENTRIES / 2);
        assert!(r.write_bytes <= MAX_WRITE_BYTES / 2);
        assert!(footprint <= MAX_FOOTPRINT / 2);
    }
    assert_eq!(settlement.lot(&lot).status, LotStatus::Settled);
}

#[test]
#[ignore = "needs `stellar contract build`"]
fn heaviest_batches_leave_headroom() {
    settle(false);
}

#[test]
#[ignore = "needs `stellar contract build`"]
fn heaviest_batches_leave_headroom_when_payouts_are_held() {
    settle(true);
}
