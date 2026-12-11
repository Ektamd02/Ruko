#![cfg(test)]
use super::*;
use soroban_sdk::testutils::{Address as _, Ledger as _};

fn setup() -> (Env, HoldsClient<'static>, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let id = env.register(Holds, ());
    let client = HoldsClient::new(&env, &id);
    let wallet = Address::generate(&env);
    let to = Address::generate(&env);
    (env, client, wallet, to)
}

#[test]
fn request_sets_the_12h_hold_and_48h_window() {
    let (env, holds, wallet, to) = setup();
    env.ledger().with_mut(|l| l.timestamp = 1_000);
    let s = holds.request(&wallet, &to);
    assert_eq!(s.unlocks_at, 1_000 + HOLD_SECONDS);
    assert_eq!(s.expires_at, 1_000 + HOLD_SECONDS + OVERRIDE_WINDOW_SECONDS);
    assert_eq!(holds.status(&wallet, &to), Some(s));
}

#[test]
fn cancel_removes_it_and_cancel_twice_fails() {
    let (_env, holds, wallet, to) = setup();
    holds.request(&wallet, &to);
    holds.cancel(&wallet, &to);
    assert_eq!(holds.status(&wallet, &to), None);
    assert_eq!(holds.try_cancel(&wallet, &to), Err(Ok(HoldsError::NoOverride.into())));
}

#[test]
fn only_the_wallet_can_request() {
    let (env, holds, wallet, to) = setup();
    env.set_auths(&[]); // no shortcuts: a real approval is needed
    assert!(holds.try_request(&wallet, &to).is_err());
}
