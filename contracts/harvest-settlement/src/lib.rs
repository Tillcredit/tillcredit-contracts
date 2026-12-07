#![no_std]
//! TillCredit harvest settlement.
//!
//! The coop operator opens a lot for a buyer at an agreed price per kilogram and records what
//! each farmer delivered. The buyer pays the whole lot in one call. `distribute` then pays
//! farmers in batches: for each one it takes the coop levy, repays any input credit to the
//! pool, and sends the rest to the farmer.

mod error;
mod events;
mod storage;
mod voucher;

use soroban_sdk::{
    contract, contractimpl, panic_with_error, token, vec, Address, Env, Symbol, Vec,
};

pub use error::SettlementError;
use events::{DeliveryRecorded, FarmerPaid, LotCancelled, LotCreated, LotPaid, LotSettled};
use storage::SettlementKey;
pub use storage::{Delivery, Lot, LotStatus};
use voucher::InputVoucherClient;

/// Farmers per lot. Bounds the size of the deliveries entry (about 60 bytes each).
pub const MAX_DELIVERIES_PER_LOT: u32 = 200;
/// Farmers paid per `distribute` call. Each farmer with debt emits about 1.1 KB of events and
/// a transaction may emit at most 16 KB, so 10 leaves headroom.
pub const MAX_BATCH: u32 = 10;
/// Highest coop levy: 2,000 bps = 20%.
pub const MAX_LEVY_BPS: u32 = 2_000;
pub const BPS_DENOMINATOR: i128 = 10_000;

#[contract]
pub struct HarvestSettlement;

#[contractimpl]
impl HarvestSettlement {
    pub fn __constructor(
        env: Env,
        admin: Address,
        token: Address,
        voucher: Address,
        pool: Address,
        treasury: Address,
        levy_bps: u32,
    ) {
        if levy_bps > MAX_LEVY_BPS {
            panic_with_error!(&env, SettlementError::LevyTooHigh);
        }
        let s = env.storage().instance();
        s.set(&SettlementKey::Admin, &admin);
        s.set(&SettlementKey::Token, &token);
        s.set(&SettlementKey::Voucher, &voucher);
        s.set(&SettlementKey::Pool, &pool);
        s.set(&SettlementKey::Treasury, &treasury);
        s.set(&SettlementKey::LevyBps, &levy_bps);
        s.set(&SettlementKey::NextLotId, &1u64);
        storage::bump_instance(&env);
    }

    /// Open a lot for `buyer` at `price_per_kg` (token units per kilogram). Returns the lot id.
    pub fn create_lot(env: Env, buyer: Address, crop: Symbol, price_per_kg: i128) -> u64 {
        storage::bump_instance(&env);
        Self::admin(env.clone()).require_auth();
        if price_per_kg <= 0 {
            panic_with_error!(&env, SettlementError::InvalidAmount);
        }
        let id: u64 = env
            .storage()
            .instance()
            .get(&SettlementKey::NextLotId)
            .unwrap_or(1);
        env.storage()
            .instance()
            .set(&SettlementKey::NextLotId, &(id + 1));
        let lot = Lot {
            id,
            buyer: buyer.clone(),
            crop: crop.clone(),
            price_per_kg,
            total_kg: 0,
            status: LotStatus::Open,
            cursor: 0,
            levy_total: 0,
        };
        storage::set_lot(&env, &lot);
        storage::set_deliveries(&env, id, &vec![&env]);
        LotCreated {
            lot_id: id,
            buyer,
            crop,
            price_per_kg,
        }
        .publish(&env);
        id
    }

    /// Record `kg` delivered by `farmer` into an open lot. Repeat deliveries are summed.
    pub fn record_delivery(env: Env, lot_id: u64, farmer: Address, kg: i128) {
        storage::bump_instance(&env);
        Self::admin(env.clone()).require_auth();
        if kg <= 0 {
            panic_with_error!(&env, SettlementError::InvalidAmount);
        }
        let mut lot = Self::open_lot(&env, lot_id);
        let mut deliveries = storage::deliveries(&env, lot_id);

        let mut merged = false;
        for i in 0..deliveries.len() {
            if let Some(mut d) = deliveries.get(i) {
                if d.farmer == farmer {
                    d.kg += kg;
                    deliveries.set(i, d);
                    merged = true;
                    break;
                }
            }
        }
        if !merged {
            if deliveries.len() >= MAX_DELIVERIES_PER_LOT {
                panic_with_error!(&env, SettlementError::TooManyDeliveries);
            }
            deliveries.push_back(Delivery {
                farmer: farmer.clone(),
                kg,
            });
        }
        lot.total_kg += kg;
        storage::set_deliveries(&env, lot_id, &deliveries);
        storage::set_lot(&env, &lot);
        DeliveryRecorded { lot_id, farmer, kg }.publish(&env);
    }

    pub fn cancel_lot(env: Env, lot_id: u64) {
        storage::bump_instance(&env);
        Self::admin(env.clone()).require_auth();
        let mut lot = Self::open_lot(&env, lot_id);
        lot.status = LotStatus::Cancelled;
        storage::set_lot(&env, &lot);
        LotCancelled { lot_id }.publish(&env);
    }

    /// The buyer pays the whole lot in one transfer. Funds wait here until `distribute` runs.
    /// Returns the amount paid.
    pub fn pay_lot(env: Env, lot_id: u64) -> i128 {
        storage::bump_instance(&env);
        let mut lot = Self::open_lot(&env, lot_id);
        lot.buyer.require_auth();
        if lot.total_kg == 0 {
            panic_with_error!(&env, SettlementError::LotEmpty);
        }
        let total = lot.total_kg * lot.price_per_kg;
        token::Client::new(&env, &storage::token(&env)).transfer(
            &lot.buyer,
            env.current_contract_address(),
            &total,
        );
        lot.status = LotStatus::Paid;
        storage::set_lot(&env, &lot);
        LotPaid {
            lot_id,
            buyer: lot.buyer,
            total,
        }
        .publish(&env);
        total
    }

    /// Pay out the next `max` farmers of a paid lot (capped at `MAX_BATCH`). For each farmer:
    /// take the coop levy, repay input credit to the pool, send the rest to the farmer.
    /// Anyone may call this: funds can only go to recorded farmers, the pool and the treasury.
    /// Returns how many farmers are still unpaid.
    pub fn distribute(env: Env, lot_id: u64, max: u32) -> u32 {
        storage::bump_instance(&env);
        let mut lot = match storage::lot(&env, lot_id) {
            Some(l) => l,
            None => panic_with_error!(&env, SettlementError::LotNotFound),
        };
        if lot.status != LotStatus::Paid {
            panic_with_error!(&env, SettlementError::LotNotPaid);
        }
        if max == 0 {
            panic_with_error!(&env, SettlementError::InvalidAmount);
        }
        let deliveries = storage::deliveries(&env, lot_id);
        let len = deliveries.len();
        let batch = if max > MAX_BATCH { MAX_BATCH } else { max };
        let end = if lot.cursor + batch > len {
            len
        } else {
            lot.cursor + batch
        };

        let this = env.current_contract_address();
        let token = token::Client::new(&env, &storage::token(&env));
        let voucher = InputVoucherClient::new(&env, &storage::voucher(&env));
        let pool = storage::pool(&env);
        let levy_bps = storage::levy_bps(&env) as i128;

        let mut levy_batch: i128 = 0;
        for i in lot.cursor..end {
            let d = match deliveries.get(i) {
                Some(d) => d,
                None => panic_with_error!(&env, SettlementError::LotNotFound),
            };
            let gross = d.kg * lot.price_per_kg;
            let levy = gross * levy_bps / BPS_DENOMINATOR;
            let net = gross - levy;
            let debt = voucher.debt_of(&d.farmer);
            let repaid = if debt < net { debt } else { net };
            if repaid > 0 {
                token.transfer(&this, &pool, &repaid);
                voucher.apply_repayment(&d.farmer, &repaid);
            }
            let paid = net - repaid;
            if paid > 0 {
                token.transfer(&this, &d.farmer, &paid);
            }
            levy_batch += levy;
            FarmerPaid {
                lot_id,
                farmer: d.farmer,
                gross,
                levy,
                repaid,
                paid,
            }
            .publish(&env);
        }
        if levy_batch > 0 {
            token.transfer(&this, storage::treasury(&env), &levy_batch);
        }
        lot.cursor = end;
        lot.levy_total += levy_batch;
        if end == len {
            lot.status = LotStatus::Settled;
            LotSettled {
                lot_id,
                levy_total: lot.levy_total,
            }
            .publish(&env);
        }
        storage::set_lot(&env, &lot);
        len - end
    }

    pub fn set_levy(env: Env, levy_bps: u32) {
        storage::bump_instance(&env);
        Self::admin(env.clone()).require_auth();
        if levy_bps > MAX_LEVY_BPS {
            panic_with_error!(&env, SettlementError::LevyTooHigh);
        }
        env.storage()
            .instance()
            .set(&SettlementKey::LevyBps, &levy_bps);
    }

    pub fn lot(env: Env, lot_id: u64) -> Lot {
        match storage::lot(&env, lot_id) {
            Some(l) => l,
            None => panic_with_error!(&env, SettlementError::LotNotFound),
        }
    }

    pub fn deliveries(env: Env, lot_id: u64) -> Vec<Delivery> {
        storage::deliveries(&env, lot_id)
    }

    pub fn levy_bps(env: Env) -> u32 {
        storage::levy_bps(&env)
    }

    pub fn treasury(env: Env) -> Address {
        storage::treasury(&env)
    }

    pub fn admin(env: Env) -> Address {
        storage::admin(&env)
    }
}

impl HarvestSettlement {
    fn open_lot(env: &Env, lot_id: u64) -> Lot {
        let lot = match storage::lot(env, lot_id) {
            Some(l) => l,
            None => panic_with_error!(env, SettlementError::LotNotFound),
        };
        if lot.status != LotStatus::Open {
            panic_with_error!(env, SettlementError::LotNotOpen);
        }
        lot
    }
}

#[cfg(test)]
mod test;
