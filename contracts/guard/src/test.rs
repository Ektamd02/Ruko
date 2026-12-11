#![cfg(test)]
// Practice runs for the Guard. Each test sets up a pretend blockchain with:
//  - the real Registry (5 reporters, 3 needed), where one scam address is listed,
//  - the Guard, pointed at that Registry,
//  - a pretend smart account that has installed the Guard.
// Then it hands the Guard a payment and checks: blocked or allowed?

use super::*;
use holds::{Holds, HoldsClient, HoldsError, HOLD_SECONDS, OVERRIDE_WINDOW_SECONDS};
use registry::Registry;
use soroban_sdk::{
    auth::{Context, ContractContext},
    symbol_short,
    testutils::{Address as _, Ledger as _},
    vec, Address, Env, IntoVal, String, Symbol, Val, Vec,
};
use stellar_accounts::smart_account::{ContextRule, ContextRuleType};

struct Setup {
    env: Env,
    guard: GuardClient<'static>,
    holds: HoldsClient<'static>,
    registry_id: Address,
    account: Address,
    rule: ContextRule,
    token: Address,
    scammer: Address,
    friend: Address,
}

fn setup() -> Setup {
    let env = Env::default();
    env.mock_all_auths(); // pretend every signature is valid

    // The real Registry, with one scam address listed by 3 of 5 reporters.
    let reporters: Vec<Address> = vec![
        &env,
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];
    let registry_id = env.register(Registry, (reporters.clone(), 3u32));
    let registry = registry::RegistryClient::new(&env, &registry_id);
    let scammer = Address::generate(&env);
    for i in 0..3 {
        registry.report(&reporters.get(i).unwrap(), &scammer);
    }
    assert!(registry.is_listed(&scammer));

    // The Guard, pointed at that Registry.
    let holds_id = env.register(Holds, ());
    let holds = HoldsClient::new(&env, &holds_id);
    let guard_id = env.register(Guard, (registry_id.clone(), holds_id));
    let guard = GuardClient::new(&env, &guard_id);

    // A pretend smart account with one rule that uses the Guard.
    let account = Address::generate(&env);
    let rule = ContextRule {
        id: 0,
        context_type: ContextRuleType::Default,
        name: String::from_str(&env, "default"),
        signers: Vec::new(&env),
        signer_ids: Vec::new(&env),
        policies: vec![&env, guard_id.clone()],
        policy_ids: vec![&env, 0u32],
        valid_until: None,
    };
    guard.install(&(), &rule, &account);

    let token = Address::generate(&env);
    let friend = Address::generate(&env);
    Setup { env, guard, holds, registry_id, account, rule, token, scammer, friend }
}

/// Builds "the account wants to call `fn_name` on `token` with these args".
fn call(env: &Env, token: &Address, fn_name: Symbol, args: Vec<Val>) -> Context {
    let _ = env;
    Context::Contract(ContractContext { contract: token.clone(), fn_name, args })
}

fn transfer(s: &Setup, to: &Address) -> Context {
    let args = vec![&s.env, s.account.into_val(&s.env), to.into_val(&s.env), 100_i128.into_val(&s.env)];
    call(&s.env, &s.token, symbol_short!("transfer"), args)
}

// Test 1: a payment to a listed scam address is blocked.
#[test]
fn transfer_to_listed_address_is_blocked() {
    let s = setup();
    let result = s.guard.try_enforce(&transfer(&s, &s.scammer), &Vec::new(&s.env), &s.rule, &s.account);
    assert_eq!(result, Err(Ok(GuardError::RecipientListed.into())));
}

// Test 2: a payment to a normal address goes through.
#[test]
fn transfer_to_clean_address_is_allowed() {
    let s = setup();
    s.guard.enforce(&transfer(&s, &s.friend), &Vec::new(&s.env), &s.rule, &s.account);
}

// Test 3: `transfer_from` (spending someone's allowance) to a scammer is blocked too.
#[test]
fn transfer_from_to_listed_address_is_blocked() {
    let s = setup();
    let args = vec![
        &s.env,
        s.account.into_val(&s.env),
        s.friend.into_val(&s.env),
        s.scammer.into_val(&s.env),
        100_i128.into_val(&s.env),
    ];
    let ctx = call(&s.env, &s.token, Symbol::new(&s.env, "transfer_from"), args);
    let result = s.guard.try_enforce(&ctx, &Vec::new(&s.env), &s.rule, &s.account);
    assert_eq!(result, Err(Ok(GuardError::RecipientListed.into())));
}

// Test 4: giving a scammer permission to spend your tokens (`approve`) is blocked.
#[test]
fn approve_listed_spender_is_blocked() {
    let s = setup();
    let args = vec![
        &s.env,
        s.account.into_val(&s.env),
        s.scammer.into_val(&s.env),
        100_i128.into_val(&s.env),
        1000_u32.into_val(&s.env),
    ];
    let ctx = call(&s.env, &s.token, symbol_short!("approve"), args);
    let result = s.guard.try_enforce(&ctx, &Vec::new(&s.env), &s.rule, &s.account);
    assert_eq!(result, Err(Ok(GuardError::RecipientListed.into())));
}

// Test 5: calls that don't move money are never blocked, even if they mention a scammer.
#[test]
fn non_payment_call_is_allowed() {
    let s = setup();
    let args = vec![&s.env, s.scammer.into_val(&s.env)];
    let ctx = call(&s.env, &s.token, symbol_short!("balance"), args);
    s.guard.enforce(&ctx, &Vec::new(&s.env), &s.rule, &s.account);
}

// Test 6: the Guard refuses to run for an account that never installed it.
#[test]
fn enforce_without_install_is_refused() {
    let s = setup();
    let stranger = Address::generate(&s.env);
    let result = s.guard.try_enforce(&transfer(&s, &s.friend), &Vec::new(&s.env), &s.rule, &stranger);
    assert_eq!(result, Err(Ok(GuardError::NotInstalled.into())));
}

// Test 7: installing twice is refused, and after uninstalling the Guard stops answering.
#[test]
fn install_and_uninstall_lifecycle() {
    let s = setup();
    assert_eq!(s.guard.try_install(&(), &s.rule, &s.account), Err(Ok(GuardError::AlreadyInstalled.into())));

    s.guard.uninstall(&s.rule, &s.account);
    let result = s.guard.try_enforce(&transfer(&s, &s.friend), &Vec::new(&s.env), &s.rule, &s.account);
    assert_eq!(result, Err(Ok(GuardError::NotInstalled.into())));
    assert_eq!(s.guard.try_uninstall(&s.rule, &s.account), Err(Ok(GuardError::NotInstalled.into())));
}

// Test 8: a payment wrapped in a smart account's `execute(...)` is still checked.
#[test]
fn transfer_wrapped_in_execute_is_blocked() {
    let s = setup();
    let inner: Vec<Val> =
        vec![&s.env, s.account.into_val(&s.env), s.scammer.into_val(&s.env), 100_i128.into_val(&s.env)];
    let args = vec![
        &s.env,
        s.token.into_val(&s.env),
        symbol_short!("transfer").into_val(&s.env),
        inner.into_val(&s.env),
    ];
    let ctx = call(&s.env, &s.account, symbol_short!("execute"), args);
    let result = s.guard.try_enforce(&ctx, &Vec::new(&s.env), &s.rule, &s.account);
    assert_eq!(result, Err(Ok(GuardError::RecipientListed.into())));
}

// Test 9: the Guard remembers which Registry it checks.
#[test]
fn registry_address_is_visible() {
    let s = setup();
    assert_eq!(s.guard.registry(), s.registry_id);
}

// ---------- added in the security self-review ----------

// Setting a scammer's allowance to 0 (taking spending rights away) is allowed.
#[test]
fn revoking_approval_from_listed_spender_is_allowed() {
    let s = setup();
    let args = vec![
        &s.env,
        s.account.into_val(&s.env),
        s.scammer.into_val(&s.env),
        0_i128.into_val(&s.env),
        0_u32.into_val(&s.env),
    ];
    let ctx = call(&s.env, &s.token, symbol_short!("approve"), args);
    s.guard.enforce(&ctx, &Vec::new(&s.env), &s.rule, &s.account);
}

// Calling a contract that is itself listed (e.g. a known drainer) is blocked,
// whatever the function is called.
#[test]
fn calling_a_listed_contract_is_blocked() {
    let s = setup();
    let args = vec![&s.env, s.account.into_val(&s.env)];
    let ctx = call(&s.env, &s.scammer, Symbol::new(&s.env, "claim_airdrop"), args);
    let result = s.guard.try_enforce(&ctx, &Vec::new(&s.env), &s.rule, &s.account);
    assert_eq!(result, Err(Ok(GuardError::RecipientListed.into())));
}

// ...also when wrapped in `execute`.
#[test]
fn execute_into_a_listed_contract_is_blocked() {
    let s = setup();
    let inner: Vec<Val> = vec![&s.env, s.account.into_val(&s.env)];
    let args = vec![
        &s.env,
        s.scammer.into_val(&s.env),
        Symbol::new(&s.env, "claim_airdrop").into_val(&s.env),
        inner.into_val(&s.env),
    ];
    let ctx = call(&s.env, &s.account, symbol_short!("execute"), args);
    let result = s.guard.try_enforce(&ctx, &Vec::new(&s.env), &s.rule, &s.account);
    assert_eq!(result, Err(Ok(GuardError::RecipientListed.into())));
}

// A broken `transfer` call (missing arguments) doesn't crash the Guard in a
// way that lets money out: it simply has no recipient to check.
#[test]
fn malformed_transfer_args_do_not_panic() {
    let s = setup();
    let args = vec![&s.env, s.account.into_val(&s.env)];
    let ctx = call(&s.env, &s.token, symbol_short!("transfer"), args);
    s.guard.enforce(&ctx, &Vec::new(&s.env), &s.rule, &s.account);
}

// Only the wallet itself can run the Guard's check for that wallet.
#[test]
fn enforce_needs_the_wallets_own_approval() {
    let s = setup();
    s.env.set_auths(&[]); // no shortcuts
    let result = s.guard.try_enforce(&transfer(&s, &s.friend), &Vec::new(&s.env), &s.rule, &s.account);
    assert!(result.is_err());
}

// ---------- 12-hour hold ----------

fn set_time(env: &Env, t: u64) {
    env.ledger().with_mut(|l| l.timestamp = t);
}

fn try_pay_scammer(s: &Setup) -> Result<(), soroban_sdk::Error> {
    match s.guard.try_enforce(&transfer(s, &s.scammer), &Vec::new(&s.env), &s.rule, &s.account) {
        Ok(_) => Ok(()),
        Err(Ok(e)) => Err(e),
        Err(Err(_)) => panic!("unexpected invoke error"),
    }
}

// Hold 1: right after asking for an override, the payment is still held.
#[test]
fn override_is_on_hold_for_12_hours() {
    let s = setup();
    set_time(&s.env, 1_000);
    let status = s.holds.request(&s.account, &s.scammer);
    assert_eq!(status.unlocks_at, 1_000 + HOLD_SECONDS);
    assert_eq!(status.expires_at, 1_000 + HOLD_SECONDS + OVERRIDE_WINDOW_SECONDS);

    assert_eq!(try_pay_scammer(&s), Err(GuardError::HoldNotOver.into()));
    set_time(&s.env, 1_000 + HOLD_SECONDS - 1); // one second before the end
    assert_eq!(try_pay_scammer(&s), Err(GuardError::HoldNotOver.into()));
}

// Hold 2: after 12 hours, the payment is allowed.
#[test]
fn override_allows_payment_after_hold() {
    let s = setup();
    set_time(&s.env, 1_000);
    s.holds.request(&s.account, &s.scammer);
    set_time(&s.env, 1_000 + HOLD_SECONDS);
    assert_eq!(try_pay_scammer(&s), Ok(()));
}

// Hold 3: 48 hours after the hold ends, the override expires and it's blocked again.
#[test]
fn override_expires_after_48_hours() {
    let s = setup();
    set_time(&s.env, 1_000);
    s.holds.request(&s.account, &s.scammer);
    set_time(&s.env, 1_000 + HOLD_SECONDS + OVERRIDE_WINDOW_SECONDS);
    assert_eq!(try_pay_scammer(&s), Err(GuardError::RecipientListed.into()));
}

// Hold 4: cancelling the override blocks the payment again.
#[test]
fn cancelled_override_blocks_again() {
    let s = setup();
    set_time(&s.env, 1_000);
    s.holds.request(&s.account, &s.scammer);
    set_time(&s.env, 1_000 + HOLD_SECONDS);
    s.holds.cancel(&s.account, &s.scammer);
    assert_eq!(s.holds.status(&s.account, &s.scammer), None);
    assert_eq!(try_pay_scammer(&s), Err(GuardError::RecipientListed.into()));
    assert_eq!(s.holds.try_cancel(&s.account, &s.scammer), Err(Ok(HoldsError::NoOverride.into())));
}

// Hold 5: an override is only for that one wallet and that one recipient.
#[test]
fn override_is_per_wallet_and_recipient() {
    let s = setup();
    set_time(&s.env, 1_000);
    let other_wallet = Address::generate(&s.env);
    s.holds.request(&other_wallet, &s.scammer);
    set_time(&s.env, 1_000 + HOLD_SECONDS);
    // Our wallet never asked, so it's still blocked.
    assert_eq!(try_pay_scammer(&s), Err(GuardError::RecipientListed.into()));
}

