//! What a stolen operator key can and cannot do.

use super::*;
use soroban_sdk::{testutils::MockAuth, testutils::MockAuthInvoke, IntoVal, Val, Vec as SVec};

/// Let only `who` sign the next call to `contract.f(args)`.
fn sign_as(s: &Setup, who: &Address, contract: &Address, f: &str, args: SVec<Val>) {
    s.env.mock_auths(&[MockAuth {
        address: who,
        invoke: &MockAuthInvoke {
            contract,
            fn_name: f,
            args,
            sub_invokes: &[],
        },
    }]);
}

#[test]
fn the_admin_is_the_operator_until_one_is_named() {
    let s = setup();
    assert_eq!(s.settlement.operator(), s.settlement.admin());
    let op = Address::generate(&s.env);
    s.settlement.set_operator(&op);
    assert_eq!(s.env.auths()[0].0, s.settlement.admin());
    assert_eq!(s.settlement.operator(), op);
    assert_ne!(s.settlement.admin(), op);
}

#[test]
fn daily_work_needs_the_operator_signature() {
    let s = setup();
    let op = Address::generate(&s.env);
    s.settlement.set_operator(&op);
    s.voucher.set_operator(&op);
    let farmer = Address::generate(&s.env);

    let lot = maize_lot(&s);
    assert_eq!(s.env.auths()[0].0, op);
    s.settlement.record_delivery(&lot, &farmer, &10);
    assert_eq!(s.env.auths()[0].0, op);
    s.settlement.cancel_lot(&lot);
    assert_eq!(s.env.auths()[0].0, op);
    let exp = s.env.ledger().timestamp() + 1_000;
    s.voucher.open_credit(&farmer, &USDC, &0, &exp);
    assert_eq!(s.env.auths()[0].0, op);
}

#[test]
fn the_operator_cannot_approve_dealers_or_take_control() {
    let s = setup();
    let op = Address::generate(&s.env);
    s.settlement.set_operator(&op);
    s.voucher.set_operator(&op);
    let (v, h) = (s.voucher.address.clone(), s.settlement.address.clone());
    let one = |x: &Address| -> SVec<Val> { (x.clone(),).into_val(&s.env) };

    sign_as(&s, &op, &v, "approve_dealer", one(&op));
    assert!(s.voucher.try_approve_dealer(&op).is_err());
    sign_as(&s, &op, &v, "write_off", one(&op));
    assert!(s.voucher.try_write_off(&op).is_err());
    sign_as(&s, &op, &v, "set_operator", one(&op));
    assert!(s.voucher.try_set_operator(&op).is_err());
    sign_as(&s, &op, &v, "propose_admin", one(&op));
    assert!(s.voucher.try_propose_admin(&op).is_err());
    sign_as(&s, &op, &h, "set_levy", (0u32,).into_val(&s.env));
    assert!(s.settlement.try_set_levy(&0).is_err());
    sign_as(&s, &op, &h, "pause", ().into_val(&s.env));
    assert!(s.settlement.try_pause().is_err());
}

#[test]
fn the_admin_cannot_do_daily_work_once_it_is_delegated() {
    let s = setup();
    let admin = s.settlement.admin();
    s.settlement.set_operator(&Address::generate(&s.env));
    let args = (s.buyer.clone(), symbol_short!("maize"), MAIZE_PRICE).into_val(&s.env);
    sign_as(&s, &admin, &s.settlement.address, "create_lot", args);
    assert!(s
        .settlement
        .try_create_lot(&s.buyer, &symbol_short!("maize"), &MAIZE_PRICE)
        .is_err());
    // Naming itself takes the work back.
    s.env.mock_all_auths();
    s.settlement.set_operator(&admin);
    maize_lot(&s);
    assert_eq!(s.env.auths()[0].0, admin);
}
