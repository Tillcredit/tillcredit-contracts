//! The withdrawal queue: order, partial payment, priority over new loans, and accounts that
//! cannot be paid.

use super::*;

/// A funder with a balance who has deposited `amount`.
fn funder(s: &Setup, amount: i128) -> Address {
    let f = Address::generate(&s.env);
    StellarAssetClient::new(&s.env, &s.token.address).mint(&f, &amount);
    s.pool.deposit(&f, &amount);
    f
}

fn lend(s: &Setup, amount: i128) {
    s.pool.disburse(&Address::generate(&s.env), &amount);
}

fn repay(s: &Setup, principal: i128, interest: i128) {
    StellarAssetClient::new(&s.env, &s.token.address)
        .mint(&s.pool.address, &(principal + interest));
    s.pool.record_repayment(&principal, &interest);
}

#[test]
fn queue_is_paid_in_order_as_repayments_arrive() {
    let s = setup();
    let a = funder(&s, 100 * USDC);
    let b = funder(&s, 100 * USDC);
    lend(&s, 200 * USDC);
    let ta = s.pool.request_withdrawal(&a, &(100 * USDC));
    let tb = s.pool.request_withdrawal(&b, &(100 * USDC));
    assert_eq!(s.pool.shares_of(&a), 0);
    assert_eq!(s.pool.process_withdrawals(&10), 200 * USDC); // nothing liquid yet

    repay(&s, 130 * USDC, 0);
    assert_eq!(s.pool.process_withdrawals(&10), 70 * USDC);
    assert_eq!(s.token.balance(&a), 100 * USDC);
    assert_eq!(s.token.balance(&b), 30 * USDC);
    assert_eq!(s.pool.withdrawal_ticket(&ta), None);
    assert_eq!(s.pool.withdrawal_ticket(&tb).unwrap().shares, 70 * USDC);

    repay(&s, 70 * USDC, 0);
    assert_eq!(s.pool.process_withdrawals(&10), 0);
    assert_eq!(s.token.balance(&b), 100 * USDC);
    assert_eq!(s.pool.total_shares(), 0);
    let q = s.pool.withdrawal_queue();
    assert_eq!((q.head, q.tail, q.shares), (2, 2, 0));
}

#[test]
fn waiting_funders_come_before_new_loans_and_new_withdrawals() {
    let s = setup();
    let a = funder(&s, 100 * USDC);
    let b = funder(&s, 100 * USDC);
    lend(&s, 150 * USDC);
    s.pool.request_withdrawal(&a, &(100 * USDC));
    assert_eq!(s.pool.liquid(), 50 * USDC);
    assert_eq!(s.pool.available(), 0);
    let short = Err(Ok(PoolError::InsufficientLiquidity.into()));
    assert_eq!(
        s.pool.try_disburse(&Address::generate(&s.env), &USDC),
        short
    );
    assert_eq!(
        s.pool.try_withdraw(&b, &USDC),
        Err(Ok(PoolError::InsufficientLiquidity.into()))
    );

    repay(&s, 80 * USDC, 0);
    assert_eq!(s.pool.available(), 30 * USDC);
    assert_eq!(s.pool.withdraw(&b, &(30 * USDC)), 30 * USDC);
    s.pool.process_withdrawals(&1);
    assert_eq!(s.token.balance(&a), 100 * USDC);
}

#[test]
fn queued_shares_share_in_interest_and_losses_until_paid() {
    let s = setup();
    let a = funder(&s, 100 * USDC);
    let b = funder(&s, 100 * USDC);
    lend(&s, 200 * USDC);
    s.pool.request_withdrawal(&a, &(100 * USDC));
    repay(&s, 100 * USDC, 20 * USDC); // assets 220, share price 1.1
    s.pool.process_withdrawals(&1);
    assert_eq!(s.token.balance(&a), 110 * USDC);

    s.pool.request_withdrawal(&b, &(100 * USDC));
    s.pool.record_loss(&(60 * USDC)); // b now owns 10 liquid + 40 lent
    s.pool.process_withdrawals(&1);
    repay(&s, 40 * USDC, 0);
    s.pool.process_withdrawals(&1);
    assert_eq!(s.token.balance(&b), 50 * USDC);
}

#[test]
fn cancel_unlocks_shares_and_the_queue_skips_the_gap() {
    let s = setup();
    let a = funder(&s, 100 * USDC);
    let b = funder(&s, 100 * USDC);
    lend(&s, 200 * USDC);
    let ta = s.pool.request_withdrawal(&a, &(60 * USDC));
    s.pool.request_withdrawal(&b, &(100 * USDC));
    assert_eq!(s.pool.cancel_withdrawal(&ta), 60 * USDC);
    assert_eq!(s.env.auths()[0].0, a);
    assert_eq!(s.pool.shares_of(&a), 100 * USDC);
    assert_eq!(
        s.pool.try_cancel_withdrawal(&ta),
        Err(Ok(PoolError::TicketNotFound.into()))
    );
    repay(&s, 100 * USDC, 0);
    assert_eq!(s.pool.process_withdrawals(&10), 0);
    assert_eq!(s.token.balance(&b), 100 * USDC);
}

/// The same trap as the v0.1.0 lot bug: one account the token refuses must not block the rest.
#[test]
fn a_funder_who_cannot_be_paid_does_not_block_the_queue() {
    let s = setup();
    let blocked = Address::from_str(
        &s.env,
        "GDG5MYHEHIRESWTR7L2QOL2ZH3KA2CB2PWAZGA3ZNN67SLN2JIRUKRSR",
    );
    let b = funder(&s, 200 * USDC);
    // This funder's trustline is gone, so write the shares they still own directly.
    s.env.as_contract(&s.pool.address, || {
        storage::set_shares(&s.env, &blocked, 50 * USDC);
        storage::set_shares(&s.env, &b, 150 * USDC);
    });
    let t = s.pool.request_withdrawal(&blocked, &(50 * USDC));
    s.pool.request_withdrawal(&b, &(150 * USDC));
    assert_eq!(s.pool.process_withdrawals(&10), 0);
    assert_eq!(s.token.balance(&b), 150 * USDC);
    assert_eq!(s.pool.shares_of(&blocked), 50 * USDC);
    assert_eq!(s.pool.withdrawal_ticket(&t), None);
    assert_eq!(s.pool.liquid(), 50 * USDC);
}

#[test]
fn one_call_handles_at_most_one_batch() {
    let s = setup();
    let a = funder(&s, 1_000 * USDC);
    for _ in 0..12 {
        s.pool.request_withdrawal(&a, &USDC);
    }
    assert_eq!(s.pool.process_withdrawals(&1_000), 2 * USDC);
    assert_eq!(s.pool.process_withdrawals(&1_000), 0);
}

#[test]
fn queue_works_while_paused() {
    let s = setup();
    let a = funder(&s, 10 * USDC);
    s.pool.pause();
    s.pool.request_withdrawal(&a, &(10 * USDC));
    assert_eq!(s.pool.process_withdrawals(&1), 0);
    assert_eq!(s.token.balance(&a), 10 * USDC);
}

#[test]
fn bad_requests_are_refused() {
    let s = setup();
    let a = funder(&s, 10 * USDC);
    assert_eq!(
        s.pool.try_request_withdrawal(&a, &0),
        Err(Ok(PoolError::InvalidAmount.into()))
    );
    assert_eq!(
        s.pool.try_request_withdrawal(&a, &(11 * USDC)),
        Err(Ok(PoolError::InsufficientShares.into()))
    );
    assert_eq!(
        s.pool.try_process_withdrawals(&0),
        Err(Ok(PoolError::InvalidAmount.into()))
    );
    lend(&s, 10 * USDC);
    s.pool.record_loss(&(10 * USDC));
    assert_eq!(
        s.pool.try_request_withdrawal(&a, &USDC),
        Err(Ok(PoolError::NothingToWithdraw.into()))
    );
    // Shares cannot be queued twice or withdrawn while queued.
    let s = setup();
    let a = funder(&s, 10 * USDC);
    s.pool.request_withdrawal(&a, &(10 * USDC));
    assert_eq!(
        s.pool.try_request_withdrawal(&a, &1),
        Err(Ok(PoolError::InsufficientShares.into()))
    );
    assert_eq!(
        s.pool.try_withdraw(&a, &1),
        Err(Ok(PoolError::InsufficientShares.into()))
    );
}

#[test]
fn queue_events_tell_the_whole_story() {
    let s = setup();
    let a = funder(&s, 10 * USDC);
    let id = s.pool.request_withdrawal(&a, &(10 * USDC));
    assert_eq!(
        s.env.events().all().filter_by_contract(&s.pool.address),
        [WithdrawalQueued {
            id,
            funder: a.clone(),
            shares: 10 * USDC
        }
        .to_xdr(&s.env, &s.pool.address)]
    );
    s.pool.process_withdrawals(&1);
    assert_eq!(
        s.env.events().all().filter_by_contract(&s.pool.address),
        [WithdrawalFilled {
            id,
            funder: a,
            amount: 10 * USDC,
            shares: 10 * USDC,
            shares_left: 0
        }
        .to_xdr(&s.env, &s.pool.address)]
    );
}
