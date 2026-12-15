#![no_std]
//! Ruko Registry: an on-chain list of known scam addresses.
//!
//! Nobody owns the list. A fixed group of reporters is set at deploy time,
//! and an address is listed only once `threshold` different reporters
//! (3 of 5 for now) have reported it. Anyone can ask `is_listed`.
//! See docs/registry-plan.md for the full plan.

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error,
    Address, Env, Vec,
};

/// Keep stored records alive for about 30 days (1 ledger is ~5 seconds),
/// topping them up whenever they drop below about 7 days.
const TTL_EXTEND_TO: u32 = 518_400;
const TTL_THRESHOLD: u32 = 120_960;

/// Upper limit on reporters, so the list stays cheap to store and check.
pub const MAX_REPORTERS: u32 = 20;

/// The labels ("keys") we file data under in the contract's storage.
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// The list of reporters (set once, at deploy).
    Reporters,
    /// How many reports it takes to list an address.
    Threshold,
    /// Which reporters have reported this address so far.
    Reports(Address),
    /// Present only once the address is listed; holds the ledger it happened on.
    Listed(Address),
}

/// The ways a call can be refused. Each gets a number so apps can tell them apart.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// Threshold is 0 or bigger than the number of reporters.
    BadThreshold = 1,
    /// The caller is not on the reporters list.
    NotAReporter = 2,
    /// This reporter already reported this address.
    AlreadyReported = 3,
    /// The same reporter appears twice in the list given at deploy.
    DuplicateReporter = 4,
    /// More reporters than the contract allows (keeps storage and costs small).
    TooManyReporters = 5,
}

/// Sent out every time a reporter reports an address.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reported {
    #[topic]
    pub address: Address,
    pub reporter: Address,
    pub count: u32,
}

/// Sent out once, when an address reaches the threshold and becomes listed.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listed {
    #[topic]
    pub address: Address,
    pub ledger: u32,
}

#[contract]
pub struct Registry;

#[contractimpl]
impl Registry {
    /// Runs once, when the contract is deployed. Saves the reporters and threshold.
    pub fn __constructor(env: Env, reporters: Vec<Address>, threshold: u32) {
        if threshold == 0 || threshold > reporters.len() {
            panic_with_error!(&env, Error::BadThreshold);
        }
        if reporters.len() > MAX_REPORTERS {
            panic_with_error!(&env, Error::TooManyReporters);
        }
        // Each reporter must be a different address, or 3-of-N would mean less.
        for (i, r) in reporters.iter().enumerate() {
            if reporters.iter().skip(i + 1).any(|other| other == r) {
                panic_with_error!(&env, Error::DuplicateReporter);
            }
        }
        env.storage().instance().set(&DataKey::Reporters, &reporters);
        env.storage().instance().set(&DataKey::Threshold, &threshold);
    }

    /// A reporter says "this address is a scam". Returns the new report count.
    pub fn report(env: Env, reporter: Address, address: Address) -> Result<u32, Error> {
        // 1. The reporter must have signed this transaction.
        reporter.require_auth();

        // 2. They must be on the reporters list.
        if !Self::reporters(env.clone()).contains(&reporter) {
            return Err(Error::NotAReporter);
        }

        // 3. Each reporter counts once per address.
        let key = DataKey::Reports(address.clone());
        let mut reports: Vec<Address> = env
            .storage()
            .persistent()
            .get(&key)
            .unwrap_or(Vec::new(&env));
        if reports.contains(&reporter) {
            return Err(Error::AlreadyReported);
        }

        // 4. Save the new report.
        reports.push_back(reporter.clone());
        let count = reports.len();
        env.storage().persistent().set(&key, &reports);
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
        env.storage()
            .instance()
            .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
        Reported { address: address.clone(), reporter, count }.publish(&env);

        // 5. If this report reaches the threshold, list the address.
        let threshold: u32 = env.storage().instance().get(&DataKey::Threshold).unwrap();
        let listed_key = DataKey::Listed(address.clone());
        if count >= threshold && !env.storage().persistent().has(&listed_key) {
            let ledger = env.ledger().sequence();
            env.storage().persistent().set(&listed_key, &ledger);
            env.storage()
                .persistent()
                .extend_ttl(&listed_key, TTL_THRESHOLD, TTL_EXTEND_TO);
            Listed { address, ledger }.publish(&env);
        }

        Ok(count)
    }

    /// The question the Guard asks: is this address on the scam list?
    pub fn is_listed(env: Env, address: Address) -> bool {
        // The Guard calls this on every payment; keep the contract itself alive too.
        env.storage().instance().extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
        let key = DataKey::Listed(address);
        let listed = env.storage().persistent().has(&key);
        if listed {
            // Keep listed records from expiring while they are being used.
            env.storage()
                .persistent()
                .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
        }
        listed
    }

    /// How many reporters have reported this address so far.
    pub fn report_count(env: Env, address: Address) -> u32 {
        env.storage()
            .persistent()
            .get::<_, Vec<Address>>(&DataKey::Reports(address))
            .map(|r| r.len())
            .unwrap_or(0)
    }

    /// Who the reporters are, so anyone can check.
    pub fn reporters(env: Env) -> Vec<Address> {
        env.storage().instance().get(&DataKey::Reporters).unwrap()
    }
}

mod test;
mod fuzz_test;
