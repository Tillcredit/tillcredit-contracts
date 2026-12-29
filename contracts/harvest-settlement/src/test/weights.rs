//! Farmers sign their own weights, and mistakes are corrected in the open.
use super::*;

fn err<T>(e: SettlementError) -> Result<T, Result<soroban_sdk::Error, soroban_sdk::InvokeError>> {
    Err(Ok(e.into()))
}

#[test]
fn a_farmer_confirms_or_disputes_the_recorded_weight() {
    let s = setup();
    let (a, b) = (Address::generate(&s.env), Address::generate(&s.env));
    let lot = maize_lot(&s);
    s.settlement.record_delivery(&lot, &a, &900);
    s.settlement.record_delivery(&lot, &b, &100);
    assert!(s.settlement.sign_delivery(&lot, &a, &900));
    assert_eq!(s.env.auths()[0].0, a);
    assert!(!s.settlement.sign_delivery(&lot, &b, &150));
    assert_eq!(
        s.settlement.signatures(&lot),
        vec![&s.env, Some(900), Some(150)]
    );
    // More weight after signing: the signature no longer matches the record.
    s.settlement.record_delivery(&lot, &a, &10);
    assert_eq!(s.settlement.signed_kg(&lot, &a), Some(900));
    assert_eq!(s.settlement.deliveries(&lot).get(0).unwrap().kg, 910);
    // The co-op agrees with b. The buyer then pays for the corrected weight.
    s.settlement.correct_delivery(&lot, &b, &150);
    assert_eq!(
        s.settlement.pay_lot(&lot, &(1_060 * MAIZE_PRICE)),
        1_060 * MAIZE_PRICE
    );
    s.settlement.distribute(&lot, &10);
    assert_eq!(s.token.balance(&b), 150 * MAIZE_PRICE * 98 / 100);
}

#[test]
fn removing_a_delivery_keeps_the_lot_consistent() {
    let s = setup();
    let who: std::vec::Vec<Address> = (0..3).map(|_| Address::generate(&s.env)).collect();
    let lot = maize_lot(&s);
    for f in &who {
        s.settlement.record_delivery(&lot, f, &100);
    }
    s.settlement.correct_delivery(&lot, &who[1], &0);
    assert_eq!(s.settlement.lot(&lot).total_kg, 200);
    assert_eq!(s.settlement.deliveries(&lot).len(), 2);
    assert_eq!(
        s.settlement.try_correct_delivery(&lot, &who[1], &5),
        err(SettlementError::NoDelivery)
    );
    s.settlement.pay_lot(&lot, &total(&s, lot));
    s.settlement.distribute(&lot, &10);
    assert_eq!(s.token.balance(&who[1]), 0);
    assert_eq!(s.token.balance(&s.settlement.address), 0);
}

#[test]
fn weights_are_final_once_the_buyer_has_paid() {
    let s = setup();
    let f = Address::generate(&s.env);
    let lot = maize_lot(&s);
    assert_eq!(
        s.settlement.try_sign_delivery(&lot, &f, &1),
        Err(Ok(SettlementError::NoDelivery.into()))
    );
    s.settlement.record_delivery(&lot, &f, &100);
    assert_eq!(
        s.settlement.try_correct_delivery(&lot, &f, &-1),
        err(SettlementError::InvalidAmount)
    );
    s.settlement.pay_lot(&lot, &total(&s, lot));
    assert_eq!(
        s.settlement.try_correct_delivery(&lot, &f, &1),
        err(SettlementError::LotNotOpen)
    );
    assert_eq!(
        s.settlement.try_sign_delivery(&lot, &f, &100),
        Err(Ok(SettlementError::LotNotOpen.into()))
    );
}

#[test]
fn nobody_can_sign_or_correct_for_someone_else() {
    let s = setup();
    let f = Address::generate(&s.env);
    let lot = maize_lot(&s);
    s.settlement.record_delivery(&lot, &f, &100);
    s.env.set_auths(&[]);
    assert!(s.settlement.try_sign_delivery(&lot, &f, &100).is_err());
    assert!(s.settlement.try_correct_delivery(&lot, &f, &1).is_err());
}
