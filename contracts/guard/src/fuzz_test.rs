#![cfg(test)]
// Random ("fuzz") tests for the Guard.
//
// The computer builds hundreds of random payments (random kind of call,
// random amount, listed or normal recipient, sometimes wrapped inside one or
// more `execute` calls) and checks the Guard gives the right answer every time.
// A second test picks random moments around a 12-hour hold and checks the
// hold timing is exact to the second.

use super::*;
use holds::{Holds, HoldsClient, HOLD_SECONDS, OVERRIDE_WINDOW_SECONDS};
use proptest::prelude::*;
use registry::{Registry, RegistryClient};
use soroban_sdk::{
    auth::{Context, ContractContext},
    testutils::{Address as _, Ledger as _},
    vec, Address, Env, IntoVal, String, Symbol, Val, Vec,
};
use stellar_accounts::smart_account::{ContextRule, ContextRuleType};

struct World {
    env: Env,
    guard: GuardClient<'static>,
    holds: HoldsClient<'static>,
    rule: ContextRule,
    account: Address,
    token: Address,
    scammer: Address,
    friend: Address,
}

fn world() -> World {
    let env = Env::default();
    env.mock_all_auths();
    let reporters: Vec<Address> = vec![
        &env,
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];
    let registry_id = env.register(Registry, (reporters.clone(), 2u32));
    let registry = RegistryClient::new(&env, &registry_id);
    let scammer = Address::generate(&env);
    registry.report(&reporters.get(0).unwrap(), &scammer);
    registry.report(&reporters.get(1).unwrap(), &scammer);

    let holds_id = env.register(Holds, ());
    let holds = HoldsClient::new(&env, &holds_id);
    let guard_id = env.register(Guard, (registry_id, holds_id));
    let guard = GuardClient::new(&env, &guard_id);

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
    World { env, guard, holds, rule, account, token, scammer, friend }
}

/// The kinds of call the computer can pick from.
#[derive(Debug, Clone, Copy)]
enum Kind {
    Transfer,
    TransferFrom,
    Approve,
    Balance, // harmless: moves no money
    Mint,    // some other function the Guard doesn't look at
}

fn kind() -> impl Strategy<Value = Kind> {
    prop_oneof![
        Just(Kind::Transfer),
        Just(Kind::TransferFrom),
        Just(Kind::Approve),
        Just(Kind::Balance),
        Just(Kind::Mint),
    ]
}

fn build(w: &World, kind: Kind, to: &Address, amount: i128) -> ContractContext {
    let e = &w.env;
    let me: Val = w.account.into_val(e);
    let to_v: Val = to.into_val(e);
    let amt: Val = amount.into_val(e);
    let (name, args): (&str, Vec<Val>) = match kind {
        Kind::Transfer => ("transfer", vec![e, me, to_v, amt]),
        Kind::TransferFrom => ("transfer_from", vec![e, me, w.friend.into_val(e), to_v, amt]),
        Kind::Approve => ("approve", vec![e, me, to_v, amt, 1000u32.into_val(e)]),
        Kind::Balance => ("balance", vec![e, to_v]),
        Kind::Mint => ("mint", vec![e, to_v, amt]),
    };
    ContractContext { contract: w.token.clone(), fn_name: Symbol::new(e, name), args }
}

/// Wraps a call inside the wallet's `execute(contract, fn, args)`.
fn wrap(w: &World, inner: ContractContext) -> ContractContext {
    let e = &w.env;
    let args = vec![
        e,
        inner.contract.into_val(e),
        inner.fn_name.into_val(e),
        inner.args.into_val(e),
    ];
    ContractContext { contract: w.account.clone(), fn_name: Symbol::new(e, "execute"), args }
}

fn check(w: &World, ctx: ContractContext) -> Result<(), GuardError> {
    match w.guard.try_enforce(&Context::Contract(ctx), &Vec::new(&w.env), &w.rule, &w.account) {
        Ok(_) => Ok(()),
        Err(Ok(e)) => Err(GuardError::try_from(e).expect("a Guard error")),
        Err(Err(_)) => panic!("the Guard failed in an unexpected way"),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Blocked exactly when the call moves money (or gives spending rights)
    /// to the listed address, however deeply it is wrapped in `execute`.
    /// Approving an amount of 0 (taking spending rights away) is allowed.
    #[test]
    fn guard_blocks_exactly_the_scam_payments(
        kind in kind(),
        to_scammer in any::<bool>(),
        amount in prop_oneof![Just(0i128), 1i128..1_000_000_000, Just(i128::MAX)],
        depth in 0usize..4,
    ) {
        let w = world();
        let to = if to_scammer { w.scammer.clone() } else { w.friend.clone() };
        let mut ctx = build(&w, kind, &to, amount);
        for _ in 0..depth {
            ctx = wrap(&w, ctx);
        }

        let moves_money_to_scammer = to_scammer && match kind {
            Kind::Transfer | Kind::TransferFrom => true,
            Kind::Approve => amount != 0,
            Kind::Balance | Kind::Mint => false,
        };
        let expected = if moves_money_to_scammer { Err(GuardError::RecipientListed) } else { Ok(()) };
        prop_assert_eq!(check(&w, ctx), expected);
    }

    /// After the owner asks to pay a listed address anyway, at any random
    /// moment: held for exactly 12h, then allowed for exactly 48h, then
    /// blocked again.
    #[test]
    fn hold_timing_is_exact(
        start in 1_000u64..1_000_000_000,
        later in prop_oneof![
            0u64..HOLD_SECONDS,
            Just(HOLD_SECONDS - 1),
            Just(HOLD_SECONDS),
            HOLD_SECONDS..HOLD_SECONDS + OVERRIDE_WINDOW_SECONDS,
            Just(HOLD_SECONDS + OVERRIDE_WINDOW_SECONDS - 1),
            Just(HOLD_SECONDS + OVERRIDE_WINDOW_SECONDS),
            HOLD_SECONDS + OVERRIDE_WINDOW_SECONDS..10 * 24 * 60 * 60,
        ],
    ) {
        let w = world();
        w.env.ledger().with_mut(|l| l.timestamp = start);
        w.holds.request(&w.account, &w.scammer);
        w.env.ledger().with_mut(|l| l.timestamp = start + later);

        let expected = if later < HOLD_SECONDS {
            Err(GuardError::HoldNotOver)
        } else if later < HOLD_SECONDS + OVERRIDE_WINDOW_SECONDS {
            Ok(())
        } else {
            Err(GuardError::RecipientListed)
        };
        let pay = build(&w, Kind::Transfer, &w.scammer.clone(), 10_000_000);
        prop_assert_eq!(check(&w, pay), expected);
    }
}
