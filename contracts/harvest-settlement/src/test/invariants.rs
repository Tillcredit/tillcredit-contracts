//! Randomised runs of the whole protocol. After every step the books must match the tokens.
//! Runs are seeded, so a failure names the seed and step that reproduce it.

use super::*;
use std::vec::Vec as StdVec;

/// xorshift64*: small, deterministic, no extra dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) % below
    }
}

fn check(s: &Setup, farmers: &[Address], funders: &[Address], lots: &[u64], at: &str) {
    let lines: StdVec<_> = farmers
        .iter()
        .filter_map(|f| s.voucher.credit_line(f))
        .collect();
    let principal: i128 = lines.iter().map(|l| l.principal).sum();
    assert_eq!(s.pool.outstanding(), principal, "outstanding {at}");
    for l in &lines {
        assert!(l.principal >= 0 && l.interest >= 0, "negative debt {at}");
        assert!(l.drawn <= l.limit, "limit exceeded {at}");
    }

    assert_eq!(
        s.token.balance(&s.pool.address),
        s.pool.liquid() + s.pool.reserve(),
        "pool tokens {at}"
    );
    let shares: i128 = funders.iter().map(|f| s.pool.shares_of(f)).sum();
    let q = s.pool.withdrawal_queue();
    let queued: i128 = (q.head..q.tail)
        .filter_map(|id| s.pool.withdrawal_ticket(&id))
        .map(|t| t.shares)
        .sum();
    assert_eq!(q.shares, queued, "queued shares {at}");
    assert_eq!(s.pool.total_shares(), shares + queued, "shares {at}");

    // Settlement holds exactly the unpaid part of paid lots, plus held payouts.
    let mut owed: i128 = farmers.iter().map(|f| s.settlement.held(f)).sum();
    for id in lots {
        let lot = s.settlement.lot(id);
        if lot.status == LotStatus::Paid {
            for d in s.settlement.deliveries(id).iter().skip(lot.cursor as usize) {
                owed += d.kg * lot.price_per_kg;
            }
        }
    }
    assert_eq!(
        s.token.balance(&s.settlement.address),
        owed,
        "settlement tokens {at}"
    );
}

/// Returns how many lots reached `Settled`, so callers can prove the run did real work.
fn run(seed: u64, steps: u32) -> usize {
    let s = setup();
    s.env.cost_estimate().budget().reset_unlimited();
    let sac = StellarAssetClient::new(&s.env, &s.token.address);
    let mut rng = Rng(seed);
    let mut farmers: StdVec<Address> = (0..5).map(|_| Address::generate(&s.env)).collect();
    farmers.push(no_trustline(&s.env));
    let mut funders: StdVec<Address> = (0..2).map(|_| Address::generate(&s.env)).collect();
    for f in &funders {
        sac.mint(f, &(5_000 * USDC));
    }
    funders.push(s.funder.clone());
    let mut lots: StdVec<u64> = StdVec::new();
    let inv = BytesN::from_array(&s.env, &[3u8; 32]);

    for step in 0..steps {
        s.env.cost_estimate().budget().reset_unlimited();
        let farmer = farmers[rng.next(farmers.len() as u64) as usize].clone();
        let funder = funders[rng.next(funders.len() as u64) as usize].clone();
        let amount = 1 + rng.next(400 * USDC as u64) as i128;
        let op = rng.next(19);
        // Calls may be refused; a refusal must leave the books unchanged too.
        match op {
            0 => {
                let _ = s.pool.try_deposit(&funder, &amount);
            }
            1 => {
                let _ = s.pool.try_withdraw(&funder, &amount);
            }
            2 => {
                let exp = s.env.ledger().timestamp() + 1_000_000;
                let bps = rng.next(5_001) as u32;
                let _ = s.voucher.try_open_credit(&farmer, &amount, &bps, &exp);
            }
            3 | 4 => drop(
                s.voucher
                    .try_redeem(&farmer, &s.dealer, &(amount / 3 + 1), &inv),
            ),
            5 => {
                let _ = s.voucher.try_repay(&s.buyer, &farmer, &(amount / 5 + 1));
            }
            6 if rng.next(4) == 0 => {
                let _ = s.voucher.try_write_off(&farmer);
            }
            7 => lots.push(maize_lot(&s)),
            8 | 9 => {
                if let Some(id) = lots.last() {
                    let kg = 1 + rng.next(900) as i128;
                    let _ = s.settlement.try_record_delivery(id, &farmer, &kg);
                }
            }
            10 => {
                if let Some(id) = lots.last() {
                    let _ = s.settlement.try_pay_lot(id, &total(&s, *id));
                }
            }
            12 => {
                let _ = s.pool.try_request_withdrawal(&funder, &amount);
            }
            13 => {
                let tail = s.pool.withdrawal_queue().tail;
                let _ = s.pool.try_cancel_withdrawal(&rng.next(tail + 1));
            }
            14 => {
                s.pool.process_withdrawals(&(1 + rng.next(4) as u32));
            }
            15 => {
                sac.mint(&s.pool.admin(), &amount);
                s.pool.add_reserve(&amount);
            }
            16 => {
                let _ = s.pool.try_remove_reserve(&amount);
            }
            17 => {
                if let Some(id) = lots.last() {
                    let kg = rng.next(500) as i128;
                    let _ = s.settlement.try_correct_delivery(id, &farmer, &kg);
                    let _ = s.settlement.try_sign_delivery(id, &farmer, &kg);
                }
            }
            18 => {
                // Up to a month passes, so some debts fall due and can be written off.
                let t = s.env.ledger().timestamp() + rng.next(30 * 86_400);
                s.env.ledger().set_timestamp(t);
            }
            _ => {
                if !lots.is_empty() {
                    let id = lots[rng.next(lots.len() as u64) as usize];
                    let max = 1 + rng.next(3) as u32;
                    let _ = s.settlement.try_distribute(&id, &max);
                }
            }
        }
        s.env.cost_estimate().budget().reset_unlimited();
        check(
            &s,
            &farmers,
            &funders,
            &lots,
            &std::format!("seed {seed} step {step} op {op}"),
        );
    }
    lots.iter()
        .filter(|id| s.settlement.lot(id).status == LotStatus::Settled)
        .count()
}

// Separate tests so they run in parallel.
#[test]
fn books_balance_seed_a() {
    let settled: usize = (1..=4).map(|i| run(i * 7_919, 120)).sum();
    assert!(settled > 0, "runs never settled a lot");
}

#[test]
fn books_balance_seed_b() {
    let settled: usize = (5..=8).map(|i| run(i * 7_919, 120)).sum();
    assert!(settled > 0, "runs never settled a lot");
}

#[test]
fn books_balance_seed_c() {
    let settled: usize = (9..=12).map(|i| run(i * 7_919, 120)).sum();
    assert!(settled > 0, "runs never settled a lot");
}
