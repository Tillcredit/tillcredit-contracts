//! Client interface for the credit-pool contract. Declared here so this crate does not depend
//! on credit-pool at build time.

use soroban_sdk::{contractclient, Address, Env};

#[allow(dead_code)]
#[contractclient(name = "CreditPoolClient")]
pub trait CreditPoolInterface {
    fn token(env: Env) -> Address;
    fn disburse(env: Env, dealer: Address, amount: i128);
    fn record_repayment(env: Env, principal: i128, interest: i128);
    fn record_loss(env: Env, principal: i128);
}
