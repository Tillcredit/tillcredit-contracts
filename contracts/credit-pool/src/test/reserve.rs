//! The co-op's reserve takes losses before funders do.
use super::*;

/// Give the admin `amount` and put it in the reserve.
fn add(s: &Setup, amount: i128) {
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.pool.admin(), &amount);
    s.pool.add_reserve(&amount);
}

fn lend(s: &Setup, amount: i128) {
    s.pool.disburse(&s.voucher, &amount);
}

#[test]
fn the_reserve_pays_for_losses_first() {
    let s = setup();
    s.pool.deposit(&s.funder, &(1_000 * USDC));
    add(&s, 100 * USDC);
    assert_eq!(s.pool.total_assets(), 1_000 * USDC); // not the funders' money
    lend(&s, 500 * USDC);

    s.pool.record_loss(&(60 * USDC));
    assert_eq!(s.pool.reserve(), 40 * USDC);
    assert_eq!(s.pool.total_assets(), 1_000 * USDC);
    // The next loss is bigger than what is left, so funders share the rest.
    s.pool.record_loss(&(100 * USDC));
    assert_eq!(s.pool.reserve(), 0);
    assert_eq!(s.pool.total_assets(), 940 * USDC);
    assert_eq!(s.token.balance(&s.pool.address), s.pool.liquid());
}

#[test]
fn the_reserve_stays_while_money_is_lent_out() {
    let s = setup();
    s.pool.deposit(&s.funder, &(1_000 * USDC));
    add(&s, 100 * USDC);
    s.pool.set_min_reserve(&1_000);
    lend(&s, USDC);
    let stuck = Err(Ok(PoolError::MoneyIsLentOut.into()));
    assert_eq!(s.pool.try_remove_reserve(&USDC), stuck);
    assert_eq!(
        s.pool.try_set_min_reserve(&999),
        Err(Ok(PoolError::MoneyIsLentOut.into()))
    );
    s.pool.set_min_reserve(&2_000);
    s.token.transfer(&s.voucher, &s.pool.address, &USDC);
    s.pool.record_repayment(&USDC, &0);
    s.pool.set_min_reserve(&0);
    assert_eq!(s.pool.remove_reserve(&(100 * USDC)), 0);
    assert_eq!(s.token.balance(&s.pool.admin()), 100 * USDC);
}

#[test]
fn lending_stops_when_the_reserve_is_too_small() {
    let s = setup();
    s.pool.deposit(&s.funder, &(1_000 * USDC));
    s.pool.set_min_reserve(&1_000); // 10%
    assert_eq!(
        s.pool.try_disburse(&s.voucher, &1),
        Err(Ok(PoolError::ReserveTooSmall.into()))
    );
    add(&s, 20 * USDC);
    lend(&s, 200 * USDC);
    assert_eq!(
        s.pool.try_disburse(&s.voucher, &1),
        Err(Ok(PoolError::ReserveTooSmall.into()))
    );
    // Funders can always leave: the minimum only stops new loans.
    s.pool.withdraw(&s.funder, &(800 * USDC));
}

#[test]
fn the_reserve_cannot_pass_for_a_repayment() {
    let s = setup();
    s.pool.deposit(&s.funder, &(1_000 * USDC));
    add(&s, 100 * USDC);
    lend(&s, 50 * USDC);
    assert_eq!(
        s.pool.try_record_repayment(&(50 * USDC), &0),
        Err(Ok(PoolError::RepaymentNotReceived.into()))
    );
}

#[test]
fn reserve_calls_are_checked_and_need_the_admin() {
    let s = setup();
    let bad = Err(Ok(PoolError::InvalidAmount.into()));
    assert_eq!(s.pool.try_add_reserve(&0), bad);
    assert_eq!(s.pool.try_remove_reserve(&1), bad);
    assert!(s.pool.try_set_min_reserve(&10_001).is_err());
    add(&s, USDC);
    s.env.set_auths(&[]);
    assert!(s.pool.try_add_reserve(&1).is_err());
    assert!(s.pool.try_remove_reserve(&1).is_err());
    assert!(s.pool.try_set_min_reserve(&1).is_err());
}
