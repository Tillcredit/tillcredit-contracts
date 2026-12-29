//! What a dishonest or careless co-op admin can and cannot do, and due dates.
use super::*;

const NO_CAPS: Limits = Limits {
    max_line: 0,
    max_dealer_window: 0,
};

fn with_guardian(s: &Setup) -> Address {
    let g = Address::generate(&s.env);
    s.voucher.propose_guardian(&g);
    s.voucher.confirm_guardian(&g);
    g
}

fn err<T>(e: VoucherError) -> Result<T, Result<soroban_sdk::Error, soroban_sdk::InvokeError>> {
    Err(Ok(e.into()))
}

fn redeem(s: &Setup, amount: i128) {
    s.voucher
        .redeem(&s.farmer, &s.dealer, &amount, &invoice(&s.env));
}

#[test]
fn the_admin_alone_cannot_pay_their_own_shop() {
    let s = setup();
    let guardian = with_guardian(&s);
    let shop = Address::generate(&s.env);
    s.voucher.approve_dealer(&shop);
    assert!(!s.voucher.is_dealer(&shop));
    assert!(s.voucher.is_pending_dealer(&shop));
    open_default(&s);
    assert_eq!(
        s.voucher
            .try_redeem(&s.farmer, &shop, &USDC, &invoice(&s.env)),
        err(VoucherError::DealerNotApproved)
    );
    s.voucher.confirm_dealer(&shop);
    assert_eq!(s.env.auths()[0].0, guardian);
    assert!(s.voucher.is_dealer(&shop));
    assert!(!s.voucher.is_pending_dealer(&shop));
    // Dealers approved before there was a guardian keep working.
    redeem(&s, USDC);
}

#[test]
fn a_withdrawn_proposal_cannot_be_confirmed() {
    let s = setup();
    assert_eq!(
        s.voucher.try_confirm_dealer(&s.dealer),
        err(VoucherError::NothingToConfirm)
    );
    with_guardian(&s);
    let shop = Address::generate(&s.env);
    s.voucher.approve_dealer(&shop);
    s.voucher.revoke_dealer(&shop);
    assert_eq!(
        s.voucher.try_confirm_dealer(&shop),
        err(VoucherError::NothingToConfirm)
    );
}

#[test]
fn only_the_guardian_can_hand_over_the_role() {
    let s = setup();
    let first = with_guardian(&s);
    let crony = Address::generate(&s.env);
    s.voucher.propose_guardian(&crony);
    assert_eq!(s.voucher.guardian(), Some(first.clone()));
    s.env.set_auths(&[]);
    assert!(s.voucher.try_confirm_guardian(&crony).is_err());
    s.env.mock_all_auths();
    // Confirming a name other than the proposed one fails, so it cannot be swapped mid-signature.
    assert_eq!(
        s.voucher.try_confirm_guardian(&first),
        err(VoucherError::NothingToConfirm)
    );
    s.voucher.confirm_guardian(&crony);
    assert_eq!(s.env.auths()[0].0, first);
    assert_eq!(s.voucher.guardian(), Some(crony));
}

#[test]
fn caps_tighten_at_once_and_loosen_only_with_the_guardian() {
    let s = setup();
    let guardian = with_guardian(&s);
    let tight = Limits {
        max_line: 100 * USDC,
        max_dealer_window: 500 * USDC,
    };
    s.voucher.set_limits(&tight);
    assert_eq!(s.voucher.limits(), tight);

    let mixed = Limits {
        max_line: 50 * USDC,
        max_dealer_window: 501 * USDC,
    };
    for looser in [mixed, NO_CAPS] {
        s.voucher.set_limits(&looser);
        assert_eq!(s.voucher.limits(), tight);
        assert_eq!(s.voucher.pending_limits(), Some(looser.clone()));
    }
    assert_eq!(
        s.voucher.try_confirm_limits(&tight),
        err(VoucherError::NothingToConfirm)
    );
    s.voucher.confirm_limits(&NO_CAPS);
    assert_eq!(s.env.auths()[0].0, guardian);
    assert_eq!(s.voucher.limits(), NO_CAPS);

    // Tightening drops a waiting proposal.
    s.voucher.set_limits(&tight);
    s.voucher.set_limits(&NO_CAPS);
    s.voucher.set_limits(&tight);
    assert_eq!(s.voucher.pending_limits(), None);
}

#[test]
fn lines_and_dealers_are_capped() {
    let s = setup();
    s.voucher.set_limits(&Limits {
        max_line: 300 * USDC,
        max_dealer_window: 120 * USDC,
    });
    let exp = s.env.ledger().timestamp() + 120 * DAY;
    assert_eq!(
        s.voucher
            .try_open_credit(&s.farmer, &(300 * USDC + 1), &0, &exp),
        err(VoucherError::LineTooLarge)
    );
    open_default(&s);
    redeem(&s, 100 * USDC);
    let more = 20 * USDC + 1;
    assert_eq!(
        s.voucher
            .try_redeem(&s.farmer, &s.dealer, &more, &invoice(&s.env)),
        err(VoucherError::DealerCapReached)
    );
    redeem(&s, 20 * USDC);
    // Another dealer has its own window.
    let other = Address::generate(&s.env);
    s.voucher.approve_dealer(&other);
    s.voucher
        .redeem(&s.farmer, &other, &(20 * USDC), &invoice(&s.env));
    // The first dealer can sell again when the 30 days are over.
    let opened = s.voucher.dealer_window(&s.dealer).start;
    s.env.ledger().set_timestamp(opened + DEALER_WINDOW - 1);
    assert_eq!(s.voucher.dealer_window(&s.dealer).spent, 120 * USDC);
    s.env.ledger().set_timestamp(opened + DEALER_WINDOW);
    assert_eq!(s.voucher.dealer_window(&s.dealer).spent, 0);
    redeem(&s, 20 * USDC);
}

#[test]
fn debt_cannot_be_written_off_before_it_is_due() {
    let s = setup();
    assert_eq!(s.voucher.due_at(&s.farmer), None);
    open_default(&s);
    redeem(&s, 100 * USDC);
    let due = s.env.ledger().timestamp() + 120 * DAY + REPAY_GRACE;
    assert_eq!(s.voucher.due_at(&s.farmer), Some(due));
    s.env.ledger().set_timestamp(due);
    assert_eq!(
        s.voucher.try_write_off(&s.farmer),
        err(VoucherError::NotDueYet)
    );
    // A drought: the operator gives more time. It can never be shortened.
    assert_eq!(
        s.voucher.try_extend_due(&s.farmer, &due),
        err(VoucherError::InvalidDueDate)
    );
    s.voucher.extend_due(&s.farmer, &(due + 30 * DAY));
    s.env.ledger().set_timestamp(due + 30 * DAY);
    assert!(s.voucher.try_write_off(&s.farmer).is_err());
    s.env.ledger().set_timestamp(due + 30 * DAY + 1);
    s.voucher.write_off(&s.farmer);
    // A new season starts with a normal due date again.
    open_default(&s);
    let now = s.env.ledger().timestamp();
    assert_eq!(
        s.voucher.due_at(&s.farmer),
        Some(now + 120 * DAY + REPAY_GRACE)
    );
}

#[test]
fn a_late_repayment_is_recorded_once_without_a_fee() {
    let s = setup();
    open_default(&s);
    redeem(&s, 100 * USDC);
    let due = s.voucher.due_at(&s.farmer).unwrap();
    s.env.ledger().set_timestamp(due + 1);
    s.voucher.repay(&s.dealer, &s.farmer, &(8 * USDC));
    assert_eq!(s.voucher.late_repayments(&s.farmer), 0);
    assert_eq!(s.voucher.debt_of(&s.farmer), 100 * USDC);
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.dealer, &(100 * USDC));
    s.voucher.repay(&s.dealer, &s.farmer, &(100 * USDC));
    assert_eq!(s.voucher.late_repayments(&s.farmer), 1);
    open_default(&s);
    redeem(&s, 10 * USDC);
    s.voucher
        .repay(&s.dealer, &s.farmer, &s.voucher.debt_of(&s.farmer));
    assert_eq!(s.voucher.late_repayments(&s.farmer), 1);
}

#[test]
fn safeguards_need_the_right_signature() {
    let s = setup();
    with_guardian(&s);
    open_default(&s);
    let who = Address::generate(&s.env);
    s.voucher.approve_dealer(&who);
    s.voucher.propose_guardian(&who);
    s.env.set_auths(&[]);
    assert!(s.voucher.try_confirm_dealer(&who).is_err());
    assert!(s.voucher.try_confirm_guardian(&who).is_err());
    assert!(s.voucher.try_propose_guardian(&who).is_err());
    assert!(s.voucher.try_set_limits(&NO_CAPS).is_err());
    assert!(s.voucher.try_extend_due(&s.farmer, &u64::MAX).is_err());
    assert_eq!(
        s.voucher.due_at(&s.farmer).map(|d| d == u64::MAX),
        Some(false)
    );
}
