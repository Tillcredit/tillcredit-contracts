//! Client interface for the input-voucher contract. Declared here so this crate does not
//! depend on input-voucher at build time.

use soroban_sdk::{contractclient, Address, Env};

#[allow(dead_code)]
#[contractclient(name = "InputVoucherClient")]
pub trait InputVoucherInterface {
    fn debt_of(env: Env, farmer: Address) -> i128;
    fn apply_repayment(env: Env, farmer: Address, amount: i128) -> i128;
}
