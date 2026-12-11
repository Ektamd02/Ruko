#![no_std]
//! Ruko Holds: where a wallet owner says "I know this address is listed as a
//! scam, I still want to pay it."
//!
//! Asking starts a 12-hour hold. During the hold, payments to that address are
//! still blocked by the Ruko Guard. After the hold, they are allowed for 48
//! hours, then the override expires. The owner can cancel at any time.
//!
//! Why a separate contract from the Guard? The owner's request must be
//! approved by their wallet, and the wallet's approval runs the Guard. A
//! contract can't be called again while it is already running (no
//! re-entry), so the request can't live inside the Guard itself.
//!
//! One Holds contract serves every wallet: each record is keyed by
//! (wallet, recipient), and only that wallet can create or cancel it.

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error,
    Address, Env,
};

/// 12 hours: time for the owner (or someone helping them) to notice and
/// cancel, e.g. if a scammer is pressuring them or has stolen a key.
pub const HOLD_SECONDS: u64 = 12 * 60 * 60;
/// After the hold, the override can be used for 48 hours, then it expires.
pub const OVERRIDE_WINDOW_SECONDS: u64 = 48 * 60 * 60;

const TTL_EXTEND_TO: u32 = 518_400; // ~30 days
const TTL_THRESHOLD: u32 = 120_960; // ~7 days

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// (wallet, recipient) -> time the override was requested.
    Override(Address, Address),
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum HoldsError {
    /// There is no override to cancel.
    NoOverride = 1,
}

/// An override request, as seen from outside.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OverrideStatus {
    pub requested_at: u64,
    /// Payments to the recipient are allowed from this time...
    pub unlocks_at: u64,
    /// ...until this time.
    pub expires_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OverrideRequested {
    #[topic]
    pub wallet: Address,
    #[topic]
    pub recipient: Address,
    pub unlocks_at: u64,
    pub expires_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OverrideCancelled {
    #[topic]
    pub wallet: Address,
    #[topic]
    pub recipient: Address,
}

fn status_from(requested_at: u64) -> OverrideStatus {
    let unlocks_at = requested_at + HOLD_SECONDS;
    OverrideStatus { requested_at, unlocks_at, expires_at: unlocks_at + OVERRIDE_WINDOW_SECONDS }
}

#[contract]
pub struct Holds;

#[contractimpl]
impl Holds {
    /// The wallet asks to pay a listed `recipient` anyway. Starts the 12-hour
    /// hold. Needs the wallet's own approval. Asking again restarts the clock.
    pub fn request(e: Env, wallet: Address, recipient: Address) -> OverrideStatus {
        wallet.require_auth();
        e.storage().instance().extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
        let now = e.ledger().timestamp();
        let key = DataKey::Override(wallet.clone(), recipient.clone());
        e.storage().persistent().set(&key, &now);
        e.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
        let status = status_from(now);
        OverrideRequested {
            wallet,
            recipient,
            unlocks_at: status.unlocks_at,
            expires_at: status.expires_at,
        }
        .publish(&e);
        status
    }

    /// Cancel an override (during or after the hold). Needs the wallet's approval.
    pub fn cancel(e: Env, wallet: Address, recipient: Address) {
        wallet.require_auth();
        let key = DataKey::Override(wallet.clone(), recipient.clone());
        if !e.storage().persistent().has(&key) {
            panic_with_error!(&e, HoldsError::NoOverride);
        }
        e.storage().persistent().remove(&key);
        OverrideCancelled { wallet, recipient }.publish(&e);
    }

    /// Is there an override for this wallet and recipient, and when does it
    /// unlock and expire? (The Guard asks this.)
    pub fn status(e: Env, wallet: Address, recipient: Address) -> Option<OverrideStatus> {
        e.storage()
            .persistent()
            .get::<_, u64>(&DataKey::Override(wallet, recipient))
            .map(status_from)
    }
}

mod test;
