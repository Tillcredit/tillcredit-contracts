//! Property tests on the share maths. proptest shrinks a failure to the smallest sequence.

use super::*;
use proptest::prelude::*;
use soroban_sdk::testutils::EnvTestConfig;
use std::{vec, vec::Vec};

#[derive(Clone, Debug)]
enum Op {
    Deposit(usize, i128),
    Withdraw(usize, i128),
    Queue(usize, i128),
    Cancel(u64),
    Process(u32),
    Lend(i128),
    Repay(i128, i128),
    Loss(i128),
    Donate(i128),
    AddReserve(i128),
    RemoveReserve(i128),
}

fn op() -> impl Strategy<Value = Op> {
    // Small and large amounts: rounding bugs show up at the small end.
    let amt = || prop_oneof![1i128..50, 1i128..5_000_000_000];
    prop_oneof![
        3 => (0usize..3, amt()).prop_map(|(f, a)| Op::Deposit(f, a)),
        2 => (0usize..3, amt()).prop_map(|(f, a)| Op::Withdraw(f, a)),
        3 => (0usize..3, amt()).prop_map(|(f, a)| Op::Queue(f, a)),
        1 => (0u64..12).prop_map(Op::Cancel),
        3 => (1u32..5).prop_map(Op::Process),
        3 => amt().prop_map(Op::Lend),
        3 => (amt(), 0i128..1_000_000).prop_map(|(p, i)| Op::Repay(p, i)),
        1 => amt().prop_map(Op::Loss),
        1 => amt().prop_map(Op::Donate),
        2 => amt().prop_map(Op::AddReserve),
        1 => amt().prop_map(Op::RemoveReserve),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn books_balance_and_only_losses_lower_the_share_price(
        ops in prop::collection::vec(op(), 1..40)
    ) {
        let env = Env::new_with_config(EnvTestConfig { capture_snapshot_at_drop: false });
        env.mock_all_auths();
        env.cost_estimate().budget().reset_unlimited();
        let admin = Address::generate(&env);
        let sac = env.register_stellar_asset_contract_v2(Address::generate(&env)).address();
        let id = env.register(CreditPool, (&admin, &sac));
        let pool = CreditPoolClient::new(&env, &id);
        pool.set_voucher(&Address::generate(&env));
        let mint = StellarAssetClient::new(&env, &sac);
        let token = TokenClient::new(&env, &sac);
        let funders: Vec<Address> = (0..3).map(|_| Address::generate(&env)).collect();
        for f in &funders {
            mint.mint(f, &1_000_000_000_000);
        }
        let mut donated = 0;

        for op in ops {
            env.cost_estimate().budget().reset_unlimited();
            let (assets, shares) = (pool.total_assets(), pool.total_shares());
            let (reserve, outstanding) = (pool.reserve(), pool.outstanding());
            let loss = matches!(op, Op::Loss(a) if a.min(outstanding) > reserve);
            match op.clone() {
                Op::Deposit(f, a) => { let _ = pool.try_deposit(&funders[f], &a); }
                Op::Withdraw(f, a) => {
                    let n = a.min(pool.shares_of(&funders[f]));
                    let _ = pool.try_withdraw(&funders[f], &n);
                }
                Op::Queue(f, a) => {
                    let n = a.min(pool.shares_of(&funders[f]));
                    let _ = pool.try_request_withdrawal(&funders[f], &n);
                }
                Op::Cancel(t) => { let _ = pool.try_cancel_withdrawal(&t); }
                Op::Process(n) => { pool.process_withdrawals(&n); }
                Op::Lend(a) => {
                    let a = a.min(pool.available());
                    let _ = pool.try_disburse(&admin, &a);
                }
                Op::Repay(p, i) => {
                    // Interest only exists while something is lent out.
                    let p = p.min(pool.outstanding());
                    if p > 0 {
                        mint.mint(&id, &(p + i));
                        pool.record_repayment(&p, &i);
                    }
                }
                Op::Loss(a) => { let _ = pool.try_record_loss(&a.min(pool.outstanding())); }
                Op::Donate(a) => { mint.mint(&id, &a); donated += a; }
                Op::AddReserve(a) => { mint.mint(&admin, &a); pool.add_reserve(&a); }
                Op::RemoveReserve(a) => { let _ = pool.try_remove_reserve(&a.min(reserve)); }
            }

            let q = pool.withdrawal_queue();
            let queued: i128 = (q.head..q.tail)
                .filter_map(|t| pool.withdrawal_ticket(&t)).map(|t| t.shares).sum();
            let held: i128 = funders.iter().map(|f| pool.shares_of(f)).sum();
            prop_assert_eq!(q.shares, queued, "queue total after {:?}", op);
            prop_assert_eq!(pool.total_shares(), held + queued, "shares after {:?}", op);
            prop_assert_eq!(token.balance(&id), pool.liquid() + pool.reserve() + donated, "tokens after {:?}", op);
            prop_assert!(pool.liquid() >= 0 && pool.outstanding() >= 0);
            prop_assert!(pool.available() >= 0 && pool.available() <= pool.liquid());

            // assets/shares never falls unless a loss is bigger than the reserve: no call lets one funder take
            // value from the others.
            let (assets2, shares2) = (pool.total_assets(), pool.total_shares());
            if !loss && shares > 0 && shares2 > 0 {
                prop_assert!(assets2 * shares >= assets * shares2, "share price fell on {:?}", op);
            }
        }
    }
}
