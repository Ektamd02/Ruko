#![cfg(test)]
// Random ("fuzz") tests for the Registry.
//
// The normal tests in test.rs check one hand-picked story each. These tests
// let the computer invent hundreds of random stories instead (random reporter
// lists, random thresholds, random sequences of reports from reporters and
// strangers) and check that the Registry's rules hold in every one of them.
// If a rule ever breaks, proptest shrinks the story to the smallest one that
// still fails and prints it.

use super::*;
use proptest::prelude::*;
use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
extern crate std;
use std::{collections::BTreeSet, vec::Vec as StdVec};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// Deploying only works with a sensible reporter list and threshold.
    /// `picks` chooses reporters from a pool of 25 addresses, so duplicates
    /// and lists longer than MAX_REPORTERS both come up.
    #[test]
    fn deploy_accepts_only_valid_settings(
        picks in proptest::collection::vec(0usize..25, 0..24),
        threshold in 0u32..26,
    ) {
        let env = Env::default();
        let pool: StdVec<Address> = (0..25).map(|_| Address::generate(&env)).collect();
        let mut reporters = Vec::new(&env);
        for p in &picks {
            reporters.push_back(pool[*p].clone());
        }

        let unique = picks.iter().collect::<BTreeSet<_>>().len();
        let should_work = threshold >= 1
            && threshold as usize <= picks.len()
            && picks.len() <= MAX_REPORTERS as usize
            && unique == picks.len();

        let deployed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            env.register(Registry, (reporters.clone(), threshold));
        }))
        .is_ok();
        prop_assert_eq!(deployed, should_work);
    }

    /// Any order of reports, from reporters and strangers, about a few
    /// addresses. After every single step:
    ///  - strangers are always refused (error #2),
    ///  - a repeat report is always refused (error #3),
    ///  - report_count is the number of different reporters so far,
    ///  - an address is listed exactly when that count reaches the threshold,
    ///  - once listed, it stays listed.
    #[test]
    fn listing_follows_the_rules_in_any_order(
        n_reporters in 1u32..=8,
        threshold_seed in 0u32..100,
        steps in proptest::collection::vec((0usize..10, 0usize..3), 1..40),
    ) {
        let env = Env::default();
        env.mock_all_auths();
        let threshold = 1 + threshold_seed % n_reporters;

        let mut reporters = Vec::new(&env);
        for _ in 0..n_reporters {
            reporters.push_back(Address::generate(&env));
        }
        // Callers 0..n_reporters are reporters; the rest are strangers.
        let callers: StdVec<Address> = (0..10)
            .map(|i| if i < n_reporters { reporters.get(i).unwrap() } else { Address::generate(&env) })
            .collect();
        let targets: StdVec<Address> = (0..3).map(|_| Address::generate(&env)).collect();

        let id = env.register(Registry, (reporters, threshold));
        let client = RegistryClient::new(&env, &id);

        // Our own simple model of what the Registry should remember.
        let mut seen: StdVec<BTreeSet<usize>> = (0..3).map(|_| BTreeSet::new()).collect();
        let mut was_listed = [false; 3];

        for (caller, target) in steps {
            let result = client.try_report(&callers[caller], &targets[target]);
            let is_reporter = (caller as u32) < n_reporters;

            if !is_reporter {
                prop_assert_eq!(result, Err(Ok(Error::NotAReporter)));
            } else if seen[target].contains(&caller) {
                prop_assert_eq!(result, Err(Ok(Error::AlreadyReported)));
            } else {
                seen[target].insert(caller);
                prop_assert_eq!(result, Ok(Ok(seen[target].len() as u32)));
            }

            for t in 0..3 {
                let count = seen[t].len() as u32;
                let listed = client.is_listed(&targets[t]);
                prop_assert_eq!(client.report_count(&targets[t]), count);
                prop_assert_eq!(listed, count >= threshold);
                if was_listed[t] {
                    prop_assert!(listed, "a listed address became unlisted");
                }
                was_listed[t] = listed;
            }
        }
    }
}
