#![cfg(test)]
//! End-to-end: a real Ruko Wallet with the Guard installed tries to pay
//! people using a real token, with real (test) signatures, not shortcuts.
//!
//! The wallet's owner is a "delegated" signer: a tiny test contract that
//! always says yes. That keeps signing simple while the wallet, the Guard,
//! the Registry and the token all run for real.

extern crate std;

use super::*;
use soroban_sdk::{
    auth::Context,
    contract, contractimpl,
    crypto::Hash,
    map,
    testutils::{Address as _, Ledger as _},
    token::{StellarAssetClient, TokenClient},
    vec,
    xdr::{
        Hash as XdrHash, HashIdPreimage, HashIdPreimageSorobanAuthorization, InvokeContractArgs,
        Limits, ScVal, SorobanAddressCredentials, SorobanAuthorizationEntry,
        SorobanAuthorizedFunction, SorobanAuthorizedInvocation, SorobanCredentials, VecM, WriteXdr,
    },
    Bytes, BytesN, IntoVal, TryFromVal,
};
use stellar_accounts::smart_account::AuthDigestPreimage;

const EXPIRATION_LEDGER: u32 = 100;

/// Every signature needs a fresh number ("nonce") so it can't be replayed.
static NEXT_NONCE: core::sync::atomic::AtomicI64 = core::sync::atomic::AtomicI64::new(1);
fn nonce() -> i64 {
    NEXT_NONCE.fetch_add(1, core::sync::atomic::Ordering::Relaxed)
}

/// The wallet owner's "key": a test contract that approves whatever it is asked.
#[contract]
struct OwnerKey;

#[contractimpl]
impl CustomAccountInterface for OwnerKey {
    type Error = SmartAccountError;
    type Signature = Val;
    fn __check_auth(_e: Env, _p: Hash<32>, _s: Val, _c: Vec<Context>) -> Result<(), Self::Error> {
        Ok(())
    }
}

struct World {
    env: Env,
    wallet: Address,
    owner: Address,
    token: TokenClient<'static>,
    holds: holds::HoldsClient<'static>,
    scammer: Address,
    friend: Address,
}

fn world() -> World {
    world_with_guard(true)
}

fn world_with_guard(install_guard: bool) -> World {
    let env = Env::default();

    // --- setup phase: shortcuts allowed (minting, reporting) ---
    env.mock_all_auths();

    let reporters: Vec<Address> = vec![
        &env,
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];
    let registry_id = env.register(registry::Registry, (reporters.clone(), 3u32));
    let registry = registry::RegistryClient::new(&env, &registry_id);
    let scammer = Address::generate(&env);
    for i in 0..3 {
        registry.report(&reporters.get(i).unwrap(), &scammer);
    }

    let holds_id = env.register(holds::Holds, ());
    let holds = holds::HoldsClient::new(&env, &holds_id);
    let guard_id = env.register(guard::Guard, (registry_id, holds_id));

    let owner = env.register(OwnerKey, ());
    let signers = vec![&env, Signer::Delegated(owner.clone())];
    let policies: Map<Address, Val> = if install_guard {
        map![&env, (guard_id.clone(), ().into_val(&env))]
    } else {
        Map::new(&env)
    };
    let wallet = env.register(Wallet, (signers, policies));

    let token_admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(token_admin);
    StellarAssetClient::new(&env, &sac.address()).mint(&wallet, &1_000);
    let token = TokenClient::new(&env, &sac.address());

    let friend = Address::generate(&env);
    World { env, wallet, owner, token, holds, scammer, friend }
}

fn to_scval<T: IntoVal<Env, Val>>(e: &Env, v: T) -> ScVal {
    ScVal::try_from_val(e, &v.into_val(e)).unwrap()
}

fn invocation(contract: &Address, name: &str, args: std::vec::Vec<ScVal>) -> SorobanAuthorizedInvocation {
    SorobanAuthorizedInvocation {
        function: SorobanAuthorizedFunction::ContractFn(InvokeContractArgs {
            contract_address: contract.into(),
            function_name: name.try_into().unwrap(),
            args: args.try_into().unwrap(),
        }),
        sub_invocations: VecM::default(),
    }
}

fn entry(addr: &Address, nonce: i64, sig: ScVal, root: SorobanAuthorizedInvocation) -> SorobanAuthorizationEntry {
    SorobanAuthorizationEntry {
        credentials: SorobanCredentials::Address(SorobanAddressCredentials {
            address: addr.into(),
            nonce,
            signature_expiration_ledger: EXPIRATION_LEDGER,
            signature: sig,
        }),
        root_invocation: root,
    }
}

/// Signs "wallet pays `to` this `amount`" the way a real wallet app would,
/// then tries the payment. Returns whether it went through.
fn pay(w: &World, to: &Address, amount: i128, with_owner_signature: bool) -> bool {
    let e = &w.env;
    let root = invocation(
        &w.token.address,
        "transfer",
        std::vec![to_scval(e, w.wallet.clone()), to_scval(e, to.clone()), to_scval(e, amount)],
    );
    sign_as_wallet(w, root, with_owner_signature);
    w.token.try_transfer(&w.wallet, to, &amount).is_ok()
}

/// Signs `root` (one call the wallet must approve) with real signatures,
/// exactly like a wallet app would, and loads them for the next call.
fn sign_as_wallet(w: &World, root: SorobanAuthorizedInvocation, with_owner_signature: bool) {
    let e = &w.env;
    let (wallet_nonce, owner_nonce) = (nonce(), nonce());

    // What the network asks the wallet to approve.
    let payload = HashIdPreimage::SorobanAuthorization(HashIdPreimageSorobanAuthorization {
        network_id: XdrHash(e.ledger().get().network_id),
        nonce: wallet_nonce,
        signature_expiration_ledger: EXPIRATION_LEDGER,
        invocation: root.clone(),
    });
    let payload_hash: BytesN<32> = e
        .crypto()
        .sha256(&Bytes::from_slice(e, &payload.to_xdr(Limits::none()).unwrap()))
        .to_bytes();

    // The wallet's signature: "rule 0, approved by the owner".
    let signer = Signer::Delegated(w.owner.clone());
    let wallet_sig = AuthPayload {
        signers: map![e, (signer, Bytes::new(e))],
        context_rule_ids: vec![e, 0u32],
    };
    let mut entries = std::vec![entry(&w.wallet, wallet_nonce, to_scval(e, wallet_sig), root)];

    // The owner's own approval of exactly this request.
    if with_owner_signature {
        let preimage = AuthDigestPreimage {
            account: w.wallet.clone(),
            signature_payload: payload_hash,
            context_rule_ids: vec![e, 0u32],
        };
        entries.push(entry(
            &w.owner,
            owner_nonce,
            ScVal::Void,
            invocation(&w.wallet, "__check_auth", std::vec![to_scval(e, preimage)]),
        ));
    }

    // --- real phase: no shortcuts, every signature is checked ---
    e.set_auths(&entries);
}

// E2E 1: paying a normal address works, and the money arrives.
#[test]
fn wallet_can_pay_a_normal_address() {
    let w = world();
    assert!(pay(&w, &w.friend, 100, true));
    assert_eq!(w.token.balance(&w.friend), 100);
    assert_eq!(w.token.balance(&w.wallet), 900);
}

// E2E 2: paying a listed scam address is blocked, and no money moves.
#[test]
fn wallet_payment_to_listed_address_is_blocked() {
    let w = world();
    assert!(!pay(&w, &w.scammer, 100, true));
    assert_eq!(w.token.balance(&w.scammer), 0);
    assert_eq!(w.token.balance(&w.wallet), 1_000);
}

// E2E 3: sanity check that signatures are real: without the owner, nothing moves.
#[test]
fn wallet_payment_without_owner_signature_fails() {
    let w = world();
    assert!(!pay(&w, &w.friend, 100, false));
    assert_eq!(w.token.balance(&w.friend), 0);
}

// E2E 4: control test. The same wallet WITHOUT the Guard can pay the scammer.
// This proves it's the Guard (not something else) that blocks in E2E 2.
#[test]
fn wallet_without_guard_can_pay_listed_address() {
    let w = world_with_guard(false);
    assert!(pay(&w, &w.scammer, 100, true));
    assert_eq!(w.token.balance(&w.scammer), 100);
}

// E2E 5: the 12-hour hold, with real signatures for every step, including the
// owner's override request (which itself has to pass the wallet's rules).
#[test]
fn wallet_override_after_12_hour_hold() {
    let w = world();
    let e = &w.env;
    e.ledger().with_mut(|l| l.timestamp = 1_000);

    // Owner asks: "let me pay this listed address anyway".
    let root = invocation(
        &w.holds.address,
        "request",
        std::vec![to_scval(e, w.wallet.clone()), to_scval(e, w.scammer.clone())],
    );
    sign_as_wallet(&w, root, true);
    let r = w.holds.try_request(&w.wallet, &w.scammer);
    assert!(r.is_ok(), "{:?}", r);

    // During the hold: still blocked.
    assert!(!pay(&w, &w.scammer, 100, true));
    assert_eq!(w.token.balance(&w.scammer), 0);

    // After 12 hours: the owner's choice wins.
    e.ledger().with_mut(|l| l.timestamp = 1_000 + holds::HOLD_SECONDS);
    assert!(pay(&w, &w.scammer, 100, true));
    assert_eq!(w.token.balance(&w.scammer), 100);
}

// Added in the security self-review: a wallet with no signers is refused.
// (A rule with only policies would let anyone act as long as the policies agree.)
#[test]
#[should_panic(expected = "Error(Contract, #1)")]
fn wallet_without_signers_is_rejected() {
    let env = Env::default();
    env.mock_all_auths();
    let reporters: Vec<Address> = vec![&env, Address::generate(&env)];
    let registry_id = env.register(registry::Registry, (reporters, 1u32));
    let holds_id = env.register(holds::Holds, ());
    let guard_id = env.register(guard::Guard, (registry_id, holds_id));
    let policies: Map<Address, Val> = map![&env, (guard_id, ().into_val(&env))];
    env.register(Wallet, (Vec::<Signer>::new(&env), policies));
}
