#![no_std]
//! Ruko Wallet: a smart wallet built on OpenZeppelin `stellar-accounts`.
//!
//! At deploy it creates one "Default" rule: these signers may approve
//! anything, and these policies (Ruko's Guard) must also say yes.
//! The Guard then gets a say on every payment this wallet makes.
//!
//! On purpose this wallet has no `execute` function, so the only way to
//! move money is a normal signed call that goes through the rules.

use soroban_sdk::{
    auth::{Context, CustomAccountInterface},
    contract, contracterror, contractimpl, panic_with_error,
    crypto::Hash,
    Address, BytesN, Env, Map, String, Val, Vec,
};
use stellar_accounts::smart_account::{
    self, AuthDigestPreimage, AuthPayload, ContextRule, ContextRuleType, Signer, SmartAccount,
    SmartAccountError,
};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum WalletError {
    /// A wallet must have at least one signer. A rule with only policies
    /// would let anyone act as long as the policies agree.
    NoSigners = 1,
}

#[contract]
pub struct Wallet;

#[contractimpl]
impl Wallet {
    /// `signers`: who can approve. `policies`: policy contract -> its settings
    /// (for the Guard, the settings are empty: `()`).
    pub fn __constructor(e: &Env, signers: Vec<Signer>, policies: Map<Address, Val>) {
        if signers.is_empty() {
            panic_with_error!(e, WalletError::NoSigners);
        }
        smart_account::add_context_rule(
            e,
            &ContextRuleType::Default,
            &String::from_str(e, "default"),
            None,
            &signers,
            &policies,
        );
    }
}

#[contractimpl]
impl CustomAccountInterface for Wallet {
    type Error = SmartAccountError;
    type Signature = AuthPayload;

    /// Called by the network whenever this wallet must approve something.
    /// Checks the signatures, then asks every policy on the rule (the Guard).
    fn __check_auth(
        e: Env,
        signature_payload: Hash<32>,
        signatures: AuthPayload,
        auth_contexts: Vec<Context>,
    ) -> Result<(), Self::Error> {
        smart_account::do_check_auth(&e, &signature_payload, &signatures, &auth_contexts)
    }
}

/// Standard rule management (add/remove signers, policies, rules).
/// These changes also need the wallet's own approval, so they pass the rules too.
#[contractimpl(contracttrait)]
impl SmartAccount for Wallet {}

mod test;
