#![no_std]
//! Ruko Guard (v0): an OpenZeppelin smart-account *policy* that blocks a
//! payment headed to an address the Ruko Registry has listed as a scam.
//!
//! How it fits together:
//! - A smart account (OpenZeppelin `stellar-accounts`) has "context rules":
//!   which signers and which policies must approve each kind of action.
//! - Ruko's Guard is one of those policies. Install it on **every rule that
//!   can move money**, so no path around it exists.
//! - Each time the account is about to act, it calls `enforce`. The Guard
//!   checks the contract being called and the recipient of token calls
//!   (`transfer`, `transfer_from`, `approve`, also when wrapped in an
//!   account's `execute`) and asks the Registry `is_listed(recipient)`. If yes, it
//!   panics, which stops the whole transaction.
//! - Hold: if the owner really wants to pay a listed address, they ask the
//!   Holds contract (`contracts/holds`). The payment stays blocked for 12
//!   hours (the hold), then is allowed for 48 hours, then the override
//!   expires. The owner can cancel at any time.
//! - If the Registry can't be reached, the call fails, so the payment is
//!   stopped too (fail closed).

use soroban_sdk::{
    auth::{Context, ContractContext},
    contract, contractclient, contracterror, contractevent, contractimpl, contracttype,
    panic_with_error, symbol_short, Address, Env, MuxedAddress, Symbol, TryFromVal, Val, Vec,
};
use stellar_accounts::{
    policies::Policy,
    smart_account::{ContextRule, Signer},
};

/// The one question the Guard asks the Registry.
#[contractclient(name = "RegistryReader")]
pub trait RegistryInterface {
    fn is_listed(env: Env, address: Address) -> bool;
}

/// An override request, as the Holds contract reports it.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OverrideStatus {
    pub requested_at: u64,
    pub unlocks_at: u64,
    pub expires_at: u64,
}

/// The one question the Guard asks the Holds contract.
#[contractclient(name = "HoldsReader")]
pub trait HoldsInterface {
    fn status(env: Env, wallet: Address, recipient: Address) -> Option<OverrideStatus>;
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// The Registry contract this Guard checks.
    Registry,
    /// Marks that `smart_account` installed the Guard on rule `id`.
    Installed(Address, u32),
    /// The Holds contract where owners ask to pay a listed address anyway.
    Holds,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum GuardError {
    /// The payment is going to an address the Registry has listed. Blocked.
    RecipientListed = 1,
    /// This account/rule never installed the Guard.
    NotInstalled = 2,
    /// This account/rule already installed the Guard.
    AlreadyInstalled = 3,
    /// An override was requested, but the 12-hour hold is not over yet.
    HoldNotOver = 4,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuardInstalled {
    #[topic]
    pub smart_account: Address,
    pub context_rule_id: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuardUninstalled {
    #[topic]
    pub smart_account: Address,
    pub context_rule_id: u32,
}

const TTL_EXTEND_TO: u32 = 518_400; // ~30 days
const TTL_THRESHOLD: u32 = 120_960; // ~7 days

#[contract]
pub struct Guard;

#[contractimpl]
impl Guard {
    /// Runs once at deploy: remember which Registry and Holds contracts to check.
    pub fn __constructor(e: Env, registry: Address, holds: Address) {
        e.storage().instance().set(&DataKey::Registry, &registry);
        e.storage().instance().set(&DataKey::Holds, &holds);
    }

    /// Which Registry this Guard checks, so anyone can verify it.
    pub fn registry(e: Env) -> Address {
        e.storage().instance().get(&DataKey::Registry).unwrap()
    }

    /// Which Holds contract this Guard checks for overrides.
    pub fn holds(e: Env) -> Address {
        e.storage().instance().get(&DataKey::Holds).unwrap()
    }
}

/// Every address this call could send money (or spending rights) to:
/// the contract being called, plus the recipient of a token call.
fn addresses_to_check(e: &Env, ctx: &ContractContext) -> Vec<Address> {
    let mut out = Vec::new(e);
    // Calling a contract that is itself listed (e.g. a known drainer) is blocked.
    out.push_back(ctx.contract.clone());

    // Some smart accounts have `execute(target, target_fn, target_args)`, which
    // makes the account itself call another contract. Look inside it, or a
    // payment could slip through wrapped in `execute`.
    if ctx.fn_name == symbol_short!("execute") && ctx.args.len() == 3 {
        let inner = (|| {
            let contract = Address::try_from_val(e, &ctx.args.get(0)?).ok()?;
            let fn_name = Symbol::try_from_val(e, &ctx.args.get(1)?).ok()?;
            let args = Vec::<Val>::try_from_val(e, &ctx.args.get(2)?).ok()?;
            Some(ContractContext { contract, fn_name, args })
        })();
        if let Some(inner) = inner {
            out.append(&addresses_to_check(e, &inner));
        }
        return out;
    }

    // Standard token functions (SEP-41 / Stellar Asset Contract):
    //   transfer(from, to, amount)                -> `to` is argument 1
    //   transfer_from(spender, from, to, amount)  -> `to` is argument 2
    //   approve(from, spender, amount, expiry)    -> `spender` is argument 1
    let index = if ctx.fn_name == symbol_short!("transfer") {
        Some(1)
    } else if ctx.fn_name == Symbol::new(e, "transfer_from") {
        Some(2)
    } else if ctx.fn_name == symbol_short!("approve") {
        // Setting an allowance to 0 *removes* a scammer's spending rights.
        // That must always be allowed.
        let amount = ctx.args.get(2).and_then(|v| i128::try_from_val(e, &v).ok());
        if amount == Some(0) { None } else { Some(1) }
    } else {
        None
    };
    if let Some(i) = index {
        // `to` may be a plain address or a "muxed" one (address + memo id).
        // Either way, check the real address underneath.
        if let Some(to) = ctx.args.get(i).and_then(|v| MuxedAddress::try_from_val(e, &v).ok()) {
            out.push_back(to.address());
        }
    }
    out
}

fn require_installed(e: &Env, rule: &ContextRule, smart_account: &Address) -> DataKey {
    let key = DataKey::Installed(smart_account.clone(), rule.id);
    if !e.storage().persistent().has(&key) {
        panic_with_error!(e, GuardError::NotInstalled);
    }
    key
}

#[contractimpl]
impl Policy for Guard {
    /// No settings needed per account: the Registry is set at deploy.
    type AccountParams = ();

    fn enforce(
        e: &Env,
        context: Context,
        _authenticated_signers: Vec<Signer>,
        context_rule: ContextRule,
        smart_account: Address,
    ) {
        smart_account.require_auth();
        let key = require_installed(e, &context_rule, &smart_account);
        e.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);

        e.storage().instance().extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);

        if let Context::Contract(ctx) = &context {
            let registry = RegistryReader::new(e, &Guard::registry(e.clone()));
            for to in addresses_to_check(e, ctx).iter() {
                if !registry.is_listed(&to) {
                    continue;
                }
                // Listed. Only allowed if the owner asked for an override,
                // the 12-hour hold is over, and it hasn't expired.
                match HoldsReader::new(e, &Guard::holds(e.clone())).status(&smart_account, &to) {
                    Some(o) => {
                        let now = e.ledger().timestamp();
                        if now < o.unlocks_at {
                            panic_with_error!(e, GuardError::HoldNotOver);
                        }
                        if now >= o.expires_at {
                            panic_with_error!(e, GuardError::RecipientListed);
                        }
                    }
                    None => panic_with_error!(e, GuardError::RecipientListed),
                }
            }
        }
    }

    fn install(e: &Env, _params: (), context_rule: ContextRule, smart_account: Address) {
        smart_account.require_auth();
        let key = DataKey::Installed(smart_account.clone(), context_rule.id);
        if e.storage().persistent().has(&key) {
            panic_with_error!(e, GuardError::AlreadyInstalled);
        }
        e.storage().persistent().set(&key, &true);
        e.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
        GuardInstalled { smart_account, context_rule_id: context_rule.id }.publish(e);
    }

    fn uninstall(e: &Env, context_rule: ContextRule, smart_account: Address) {
        smart_account.require_auth();
        let key = require_installed(e, &context_rule, &smart_account);
        e.storage().persistent().remove(&key);
        GuardUninstalled { smart_account, context_rule_id: context_rule.id }.publish(e);
    }
}

mod test;
mod fuzz_test;
