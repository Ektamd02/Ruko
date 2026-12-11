#![cfg(test)]
// Practice runs for the Registry. Each test starts a fresh pretend
// blockchain, deploys the Registry with 5 test reporters, and checks
// one rule from docs/registry-plan.md.

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Events as _},
    vec, Address, Env, Event, Vec,
};

/// Helper: deploy a Registry with 5 made-up reporters and a threshold of 3.
fn setup() -> (Env, Address, RegistryClient<'static>, Vec<Address>) {
    let env = Env::default();
    // Pretend every signature is valid, so tests can focus on the rules.
    env.mock_all_auths();

    let reporters = vec![
        &env,
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];
    let contract_id = env.register(Registry, (reporters.clone(), 3u32));
    let client = RegistryClient::new(&env, &contract_id);
    (env, contract_id, client, reporters)
}

// Test 1: a brand-new address is not listed.
#[test]
fn new_address_is_not_listed() {
    let (env, _, client, _) = setup();
    let someone = Address::generate(&env);

    assert!(!client.is_listed(&someone));
    assert_eq!(client.report_count(&someone), 0);
}

// Test 2: one report counts, but is not enough to list.
#[test]
fn one_report_is_not_enough() {
    let (env, _, client, reporters) = setup();
    let scammer = Address::generate(&env);

    client.report(&reporters.get(0).unwrap(), &scammer);

    assert_eq!(client.report_count(&scammer), 1);
    assert!(!client.is_listed(&scammer));
}

// Test 3: three different reporters -> listed, and a `listed` event fires.
#[test]
fn three_reports_list_the_address() {
    let (env, contract_id, client, reporters) = setup();
    let scammer = Address::generate(&env);

    client.report(&reporters.get(0).unwrap(), &scammer);
    client.report(&reporters.get(1).unwrap(), &scammer);
    assert!(!client.is_listed(&scammer)); // 2 is still not enough

    let third = reporters.get(2).unwrap();
    client.report(&third, &scammer);

    // The third report should have sent out two events: `reported` and `listed`.
    // (Check right away: the test only remembers events from the latest call.)
    let ledger = env.ledger().sequence();
    assert_eq!(
        env.events().all().filter_by_contract(&contract_id),
        [
            Reported { address: scammer.clone(), reporter: third, count: 3 }
                .to_xdr(&env, &contract_id),
            Listed { address: scammer.clone(), ledger }.to_xdr(&env, &contract_id),
        ]
    );

    assert!(client.is_listed(&scammer));
    assert_eq!(client.report_count(&scammer), 3);
}

// Test 4: the same reporter reporting twice only counts once.
#[test]
fn same_reporter_counts_once() {
    let (env, _, client, reporters) = setup();
    let scammer = Address::generate(&env);
    let first = reporters.get(0).unwrap();

    client.report(&first, &scammer);
    let second_try = client.try_report(&first, &scammer);

    assert_eq!(second_try, Err(Ok(Error::AlreadyReported)));
    assert_eq!(client.report_count(&scammer), 1);
}

// Test 5: someone who is not a reporter cannot report.
#[test]
fn outsider_cannot_report() {
    let (env, _, client, _) = setup();
    let outsider = Address::generate(&env);
    let scammer = Address::generate(&env);

    let result = client.try_report(&outsider, &scammer);

    assert_eq!(result, Err(Ok(Error::NotAReporter)));
    assert_eq!(client.report_count(&scammer), 0);
}

// Test 6: the Registry refuses to start with a silly threshold.
#[test]
#[should_panic(expected = "Error(Contract, #1)")]
fn threshold_of_zero_is_rejected() {
    let env = Env::default();
    let reporters = vec![&env, Address::generate(&env), Address::generate(&env)];
    env.register(Registry, (reporters, 0u32));
}

#[test]
#[should_panic(expected = "Error(Contract, #1)")]
fn threshold_above_reporter_count_is_rejected() {
    let env = Env::default();
    let reporters = vec![&env, Address::generate(&env), Address::generate(&env)];
    env.register(Registry, (reporters, 3u32));
}

// ---------- added in the security self-review ----------

// The same reporter listed twice at deploy is refused (it would weaken 3-of-N).
#[test]
#[should_panic(expected = "Error(Contract, #4)")]
fn duplicate_reporters_are_rejected() {
    let env = Env::default();
    let a = Address::generate(&env);
    let reporters = vec![&env, a.clone(), a, Address::generate(&env)];
    env.register(Registry, (reporters, 2u32));
}

// More than MAX_REPORTERS is refused (keeps storage and costs small).
#[test]
#[should_panic(expected = "Error(Contract, #5)")]
fn too_many_reporters_are_rejected() {
    let env = Env::default();
    let mut reporters = Vec::new(&env);
    for _ in 0..(MAX_REPORTERS + 1) {
        reporters.push_back(Address::generate(&env));
    }
    env.register(Registry, (reporters, 3u32));
}

// Exactly MAX_REPORTERS is fine.
#[test]
fn max_reporters_is_allowed() {
    let env = Env::default();
    let mut reporters = Vec::new(&env);
    for _ in 0..MAX_REPORTERS {
        reporters.push_back(Address::generate(&env));
    }
    env.register(Registry, (reporters, 3u32));
}

// `is_listed` keeps the Registry itself from expiring, since the Guard calls
// it on every payment. (If the Registry expired, every payment would be
// stopped, because the Guard fails closed.)
#[test]
fn is_listed_keeps_registry_alive() {
    use soroban_sdk::testutils::storage::Instance as _;
    let (env, contract_id, client, _) = setup();
    let before = env.as_contract(&contract_id, || env.storage().instance().get_ttl());
    client.is_listed(&Address::generate(&env));
    let after = env.as_contract(&contract_id, || env.storage().instance().get_ttl());
    assert!(after >= before);
    assert!(after >= TTL_EXTEND_TO);
}

// Reporting a listed address again by a 4th reporter still works and doesn't
// emit a second `listed` event.
#[test]
fn fourth_report_does_not_relist() {
    let (env, contract_id, client, reporters) = setup();
    let scammer = Address::generate(&env);
    for i in 0..3 {
        client.report(&reporters.get(i).unwrap(), &scammer);
    }
    let fourth = reporters.get(3).unwrap();
    client.report(&fourth, &scammer);
    assert_eq!(
        env.events().all().filter_by_contract(&contract_id),
        [Reported { address: scammer.clone(), reporter: fourth, count: 4 }.to_xdr(&env, &contract_id)]
    );
    assert!(client.is_listed(&scammer));
}
