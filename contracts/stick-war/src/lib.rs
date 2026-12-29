#![no_std]
//! XLM Stick War — Soroban Battle Epoch settlement.
//!
//! The contract is a non-custodial public scoreboard. It never holds,
//! stakes, or moves any funds. An off-chain settler aggregates real
//! buy/sell aggressor volume for one epoch and records the result here
//! so anyone can verify battle history on Stellar testnet.
//!
//! Scaling (integer only, no floats on-chain):
//! - `buy_vol_units` / `sell_vol_units`: XLM volume multiplied by 10^7
//!   (the same exponent as stroops, but these are volume statistics,
//!   not token amounts held by the contract).
//! - `ref_price`: USD price of 1 XLM multiplied by 10^7
//!   (for example $0.1145000 is stored as 1_145_000).
//! - `closed_at`: Unix seconds when the epoch closed off-chain.

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, Address, Env, Vec,
};

/// Roughly 30 days of ledgers (5s close time), used for TTL bumps.
const TTL_THRESHOLD: u32 = 100_000;
const TTL_EXTEND_TO: u32 = 518_400;
/// Hard bound for `get_recent_epochs` so reads stay footprint-safe.
const MAX_RECENT: u32 = 20;
/// Hard bound on how far back `get_recent_epochs` scans for records.
const MAX_SCAN: u64 = 100;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    EpochAlreadySettled = 3,
    EpochClosed = 4,
    AlreadyPicked = 5,
    InvalidInput = 6,
    WinnerMismatch = 7,
    EpochNotFound = 8,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Winner {
    Bull = 0,
    Bear = 1,
    Draw = 2,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Side {
    Bull = 0,
    Bear = 1,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EpochRecord {
    pub epoch_id: u64,
    pub buy_vol_units: i128,
    pub sell_vol_units: i128,
    pub ref_price: i128,
    pub winner: Winner,
    pub closed_at: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SideCounts {
    pub bull: u32,
    pub bear: u32,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Settler,
    LatestEpochId,
    Epoch(u64),
    Pick(Address, u64),
    SideCounts(u64),
}

/// Emitted when an epoch is settled. Topic: epoch_id. Data: the record.
#[contractevent]
pub struct EpochSettled {
    #[topic]
    pub epoch_id: u64,
    pub record: EpochRecord,
}

/// Emitted when a user picks a side. Topic: epoch_id. Data: user, side.
#[contractevent]
pub struct SideJoined {
    #[topic]
    pub epoch_id: u64,
    pub user: Address,
    pub side: Side,
}

#[contract]
pub struct StickWar;

#[contractimpl]
impl StickWar {
    /// One-time setup. `admin` authorizes initialization; `settler` is
    /// the only address allowed to settle epochs afterwards.
    pub fn initialize(env: Env, admin: Address, settler: Address) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(Error::AlreadyInitialized);
        }
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Settler, &settler);
        env.storage()
            .instance()
            .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
        Ok(())
    }

    /// Record the result of one finished epoch. Settler-only.
    /// Rejects double-settlement and a winner that contradicts the
    /// recorded aggressor volumes.
    pub fn settle_epoch(
        env: Env,
        epoch_id: u64,
        buy_vol_units: i128,
        sell_vol_units: i128,
        ref_price: i128,
        winner: Winner,
        closed_at: u64,
    ) -> Result<EpochRecord, Error> {
        let settler: Address = env
            .storage()
            .instance()
            .get(&DataKey::Settler)
            .ok_or(Error::NotInitialized)?;
        settler.require_auth();

        if buy_vol_units < 0 || sell_vol_units < 0 || ref_price <= 0 || closed_at == 0 {
            return Err(Error::InvalidInput);
        }
        let expected = if buy_vol_units > sell_vol_units {
            Winner::Bull
        } else if sell_vol_units > buy_vol_units {
            Winner::Bear
        } else {
            Winner::Draw
        };
        if winner != expected {
            return Err(Error::WinnerMismatch);
        }

        let key = DataKey::Epoch(epoch_id);
        if env.storage().persistent().has(&key) {
            return Err(Error::EpochAlreadySettled);
        }

        let record = EpochRecord {
            epoch_id,
            buy_vol_units,
            sell_vol_units,
            ref_price,
            winner,
            closed_at,
        };
        env.storage().persistent().set(&key, &record);
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);

        let latest: u64 = env
            .storage()
            .instance()
            .get(&DataKey::LatestEpochId)
            .unwrap_or(0);
        if epoch_id > latest {
            env.storage()
                .instance()
                .set(&DataKey::LatestEpochId, &epoch_id);
        }
        env.storage()
            .instance()
            .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);

        EpochSettled {
            epoch_id,
            record: record.clone(),
        }
        .publish(&env);
        Ok(record)
    }

    /// Commit Bull or Bear for an epoch that is not settled yet.
    /// Non-custodial: no funds are staked, this only records a pick.
    /// One pick per user per epoch; picks cannot be changed.
    pub fn join_side(env: Env, user: Address, epoch_id: u64, side: Side) -> Result<(), Error> {
        user.require_auth();
        if env
            .storage()
            .persistent()
            .has(&DataKey::Epoch(epoch_id))
        {
            return Err(Error::EpochClosed);
        }
        let pick_key = DataKey::Pick(user.clone(), epoch_id);
        if env.storage().persistent().has(&pick_key) {
            return Err(Error::AlreadyPicked);
        }
        env.storage().persistent().set(&pick_key, &side);
        env.storage()
            .persistent()
            .extend_ttl(&pick_key, TTL_THRESHOLD, TTL_EXTEND_TO);

        let counts_key = DataKey::SideCounts(epoch_id);
        let mut counts: SideCounts = env
            .storage()
            .persistent()
            .get(&counts_key)
            .unwrap_or(SideCounts { bull: 0, bear: 0 });
        match side {
            Side::Bull => counts.bull += 1,
            Side::Bear => counts.bear += 1,
        }
        env.storage().persistent().set(&counts_key, &counts);
        env.storage()
            .persistent()
            .extend_ttl(&counts_key, TTL_THRESHOLD, TTL_EXTEND_TO);

        SideJoined {
            epoch_id,
            user,
            side,
        }
        .publish(&env);
        Ok(())
    }

    pub fn get_epoch(env: Env, epoch_id: u64) -> Result<EpochRecord, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Epoch(epoch_id))
            .ok_or(Error::EpochNotFound)
    }

    pub fn get_latest_epoch(env: Env) -> Result<EpochRecord, Error> {
        let latest: u64 = env
            .storage()
            .instance()
            .get(&DataKey::LatestEpochId)
            .ok_or(Error::EpochNotFound)?;
        Self::get_epoch(env, latest)
    }

    /// Newest first. `limit` is clamped to MAX_RECENT and the backward
    /// scan to MAX_SCAN epoch ids, so the read is always bounded.
    pub fn get_recent_epochs(env: Env, limit: u32) -> Vec<EpochRecord> {
        let limit = limit.min(MAX_RECENT);
        let mut out = Vec::new(&env);
        let latest: u64 = match env.storage().instance().get(&DataKey::LatestEpochId) {
            Some(v) => v,
            None => return out,
        };
        let mut id = latest;
        let mut scanned: u64 = 0;
        while out.len() < limit && scanned < MAX_SCAN {
            if let Some(record) = env
                .storage()
                .persistent()
                .get::<DataKey, EpochRecord>(&DataKey::Epoch(id))
            {
                out.push_back(record);
            }
            scanned += 1;
            if id == 0 {
                break;
            }
            id -= 1;
        }
        out
    }

    pub fn get_user_pick(env: Env, user: Address, epoch_id: u64) -> Option<Side> {
        env.storage()
            .persistent()
            .get(&DataKey::Pick(user, epoch_id))
    }

    pub fn get_side_counts(env: Env, epoch_id: u64) -> SideCounts {
        env.storage()
            .persistent()
            .get(&DataKey::SideCounts(epoch_id))
            .unwrap_or(SideCounts { bull: 0, bear: 0 })
    }
}

#[cfg(test)]
mod test;
