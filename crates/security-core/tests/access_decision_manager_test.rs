//! Port of Tests/Authorization/AccessDecisionManagerTest.php and the
//! strategy tests (Tests/Authorization/Strategy/*StrategyTest.php, over
//! `Test/AccessDecisionStrategyTestCase.php`).
//!
//! Upstream: symfony/security-core Tests/Authorization/AccessDecisionManagerTest.php Tests/Authorization/Strategy/AffirmativeStrategyTest.php Tests/Authorization/Strategy/ConsensusStrategyTest.php Tests/Authorization/Strategy/PriorityStrategyTest.php Tests/Authorization/Strategy/UnanimousStrategyTest.php Test/AccessDecisionStrategyTestCase.php

use std::sync::Arc;

use php_value::Value;
use rstest::rstest;
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::authorization::access_decision_manager::MultipleAttributes;
use symfony_security_core::authorization::strategy::{
    AccessDecisionStrategyInterface, AffirmativeStrategy, AllAbstain, ConsensusStrategy,
    PriorityStrategy, Results, UnanimousStrategy,
};
use symfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, VoterInterface,
};
use symfony_security_core::authorization::{AccessDecisionManager, AccessDecisionManagerInterface};
use symfony_security_core::exception::Error;

use crate::common::same;
use crate::mocks::MockVoter;

fn attributes(attributes: &[&str]) -> Vec<Value> {
    attributes.iter().map(|a| Value::from(*a)).collect()
}

/// The strategy of `testVoterCalls`: the first vote is a denial, the
/// second a grant, which decides.
struct VoterCallsStrategy;

impl AccessDecisionStrategyInterface for VoterCallsStrategy {
    fn decide(&self, results: &mut Results<'_>) -> Result<bool, Error> {
        for (i, result) in results.enumerate() {
            match i {
                0 => assert_eq!(ACCESS_DENIED, result?),
                1 => {
                    assert_eq!(ACCESS_GRANTED, result?);

                    return Ok(true);
                }
                _ => {}
            }
        }

        Ok(false)
    }

    fn name(&self) -> String {
        "VoterCallsStrategy@anonymous".to_owned()
    }
}

#[test]
fn testVoterCalls() {
    let denied = MockVoter::voting(ACCESS_DENIED);
    let granted = MockVoter::voting(ACCESS_GRANTED);
    let unexpected = MockVoter::voting(ACCESS_GRANTED);
    let calls = [
        Arc::clone(&denied.votes),
        Arc::clone(&granted.votes),
        Arc::clone(&unexpected.votes),
    ];
    let voters: Vec<Box<dyn VoterInterface>> =
        vec![Box::new(denied), Box::new(granted), Box::new(unexpected)];

    let manager = AccessDecisionManager::new(voters, Some(Box::new(VoterCallsStrategy)));

    assert!(
        manager
            .decide(
                &NullToken::new_ref(),
                &attributes(&["ROLE_FOO"]),
                &Value::Null,
                None
            )
            .unwrap()
    );
    let counts: Vec<usize> = calls.iter().map(|c| c.lock().unwrap().len()).collect();
    assert_eq!(vec![1, 1, 0], counts);
}

#[test]
fn testCacheableVoters() {
    let token = NullToken::new_ref();
    let voter = MockVoter::cacheable(ACCESS_GRANTED, vec![true], true);
    let (vote_calls, attribute_calls, type_calls) = (
        Arc::clone(&voter.votes),
        Arc::clone(&voter.attribute_calls),
        Arc::clone(&voter.type_calls),
    );

    let manager = AccessDecisionManager::new(vec![Box::new(voter)], None);
    assert!(
        manager
            .decide(&token, &attributes(&["foo"]), &Value::from("bar"), None)
            .unwrap()
    );
    assert_eq!(vec!["foo".to_owned()], *attribute_calls.lock().unwrap());
    assert_eq!(vec!["string".to_owned()], *type_calls.lock().unwrap());
    let vote_calls = vote_calls.lock().unwrap();
    assert_eq!(1, vote_calls.len());
    assert!(same(&token, vote_calls[0].token.as_ref().unwrap()));
    assert_eq!(Value::from("bar"), vote_calls[0].subject);
    assert_eq!(attributes(&["foo"]), vote_calls[0].attributes);
}

#[test]
fn testCacheableVotersIgnoresNonStringAttributes() {
    let token = NullToken::new_ref();
    let voter = MockVoter::cacheable(ACCESS_GRANTED, vec![true], true);
    let (vote_calls, attribute_calls, type_calls) = (
        Arc::clone(&voter.votes),
        Arc::clone(&voter.attribute_calls),
        Arc::clone(&voter.type_calls),
    );

    let manager = AccessDecisionManager::new(vec![Box::new(voter)], None);
    assert!(
        manager
            .decide(&token, &[Value::Int(1337)], &Value::from("bar"), None)
            .unwrap()
    );
    assert!(attribute_calls.lock().unwrap().is_empty());
    assert_eq!(vec!["string".to_owned()], *type_calls.lock().unwrap());
    assert_eq!(
        vec![Value::Int(1337)],
        vote_calls.lock().unwrap()[0].attributes
    );
}

#[test]
fn testCacheableVotersWithMultipleAttributes() {
    let token = NullToken::new_ref();
    let voter = MockVoter::cacheable(ACCESS_GRANTED, vec![false, true], true);
    let (vote_calls, attribute_calls, type_calls) = (
        Arc::clone(&voter.votes),
        Arc::clone(&voter.attribute_calls),
        Arc::clone(&voter.type_calls),
    );

    let manager = AccessDecisionManager::new(vec![Box::new(voter)], None);
    assert!(
        manager
            .decide_with(
                &token,
                &attributes(&["foo", "bar"]),
                &Value::from("bar"),
                None,
                MultipleAttributes::Allow,
            )
            .unwrap()
    );
    assert_eq!(
        vec!["foo".to_owned(), "bar".to_owned()],
        *attribute_calls.lock().unwrap()
    );
    assert_eq!(vec!["string".to_owned()], *type_calls.lock().unwrap());
    assert_eq!(
        attributes(&["foo", "bar"]),
        vote_calls.lock().unwrap()[0].attributes
    );
}

#[test]
fn testCacheableVotersWithEmptyAttributes() {
    let token = NullToken::new_ref();
    let voter = MockVoter::cacheable(ACCESS_GRANTED, vec![true], true);
    let (vote_calls, attribute_calls, type_calls) = (
        Arc::clone(&voter.votes),
        Arc::clone(&voter.attribute_calls),
        Arc::clone(&voter.type_calls),
    );

    let manager = AccessDecisionManager::new(vec![Box::new(voter)], None);
    assert!(
        manager
            .decide(&token, &[], &Value::from("bar"), None)
            .unwrap()
    );
    assert!(attribute_calls.lock().unwrap().is_empty());
    assert_eq!(vec!["string".to_owned()], *type_calls.lock().unwrap());
    assert_eq!(1, vote_calls.lock().unwrap().len());
}

#[test]
fn testCacheableVotersSupportsMethodsCalledOnce() {
    let token = NullToken::new_ref();
    let voter = MockVoter::cacheable(ACCESS_GRANTED, vec![true], true);
    let (vote_calls, attribute_calls, type_calls) = (
        Arc::clone(&voter.votes),
        Arc::clone(&voter.attribute_calls),
        Arc::clone(&voter.type_calls),
    );

    let manager = AccessDecisionManager::new(vec![Box::new(voter)], None);
    for _ in 0..2 {
        assert!(
            manager
                .decide(&token, &attributes(&["foo"]), &Value::from("bar"), None)
                .unwrap()
        );
    }
    assert_eq!(1, attribute_calls.lock().unwrap().len());
    assert_eq!(1, type_calls.lock().unwrap().len());
    assert_eq!(2, vote_calls.lock().unwrap().len());
}

#[test]
fn testCacheableVotersNotCalled() {
    let token = NullToken::new_ref();
    let voter = MockVoter::cacheable(ACCESS_GRANTED, vec![false], true);
    let (vote_calls, attribute_calls, type_calls) = (
        Arc::clone(&voter.votes),
        Arc::clone(&voter.attribute_calls),
        Arc::clone(&voter.type_calls),
    );

    let manager = AccessDecisionManager::new(vec![Box::new(voter)], None);
    assert!(
        !manager
            .decide(&token, &attributes(&["foo"]), &Value::from("bar"), None)
            .unwrap()
    );
    assert_eq!(vec!["foo".to_owned()], *attribute_calls.lock().unwrap());
    assert!(type_calls.lock().unwrap().is_empty());
    assert!(vote_calls.lock().unwrap().is_empty());
}

#[test]
fn testCacheableVotersWithMultipleAttributesAndNonString() {
    let token = NullToken::new_ref();
    let voter = MockVoter::cacheable(ACCESS_GRANTED, vec![false], true);
    let (vote_calls, attribute_calls, type_calls) = (
        Arc::clone(&voter.votes),
        Arc::clone(&voter.attribute_calls),
        Arc::clone(&voter.type_calls),
    );

    let manager = AccessDecisionManager::new(vec![Box::new(voter)], None);
    assert!(
        manager
            .decide_with(
                &token,
                &[Value::from("foo"), Value::Int(1337)],
                &Value::from("bar"),
                None,
                MultipleAttributes::Allow,
            )
            .unwrap()
    );
    // Voter does not support "foo", but given 1337 is not a string, it implicitly supports it.
    assert_eq!(vec!["foo".to_owned()], *attribute_calls.lock().unwrap());
    assert_eq!(vec!["string".to_owned()], *type_calls.lock().unwrap());
    assert_eq!(
        vec![Value::from("foo"), Value::Int(1337)],
        vote_calls.lock().unwrap()[0].attributes
    );
}

/// `getVoters($grants, $denies, $abstains)`.
fn get_voters(grants: usize, denies: usize, abstains: usize) -> Vec<i32> {
    [
        vec![ACCESS_GRANTED; grants],
        vec![ACCESS_DENIED; denies],
        vec![ACCESS_ABSTAIN; abstains],
    ]
    .concat()
}

/// `AccessDecisionStrategyTestCase::testDecide()`.
fn test_decide(
    strategy: Box<dyn AccessDecisionStrategyInterface>,
    voters: Vec<i32>,
    expected: bool,
) {
    let voters: Vec<Box<dyn VoterInterface>> = voters
        .into_iter()
        .map(|vote| Box::new(MockVoter::voting(vote)) as Box<dyn VoterInterface>)
        .collect();
    let manager = AccessDecisionManager::new(voters, Some(strategy));

    assert_eq!(
        expected,
        manager
            .decide(
                &NullToken::new_ref(),
                &attributes(&["ROLE_FOO"]),
                &Value::Null,
                None
            )
            .unwrap()
    );
}

#[rstest]
#[case::grant(AllAbstain::Deny, get_voters(1, 0, 0), true)]
#[case::grant_and_denies(AllAbstain::Deny, get_voters(1, 2, 0), true)]
#[case::deny(AllAbstain::Deny, get_voters(0, 1, 0), false)]
#[case::abstain(AllAbstain::Deny, get_voters(0, 0, 1), false)]
#[case::abstain_allowed(AllAbstain::Allow, get_voters(0, 0, 1), true)]
fn affirmative_testDecide(
    #[case] all_abstain: AllAbstain,
    #[case] voters: Vec<i32>,
    #[case] expected: bool,
) {
    test_decide(
        Box::new(AffirmativeStrategy::new(all_abstain)),
        voters,
        expected,
    );
}

#[rstest]
#[case::grant(ConsensusStrategy::default(), get_voters(1, 0, 0), true)]
#[case::more_denies(ConsensusStrategy::default(), get_voters(1, 2, 0), false)]
#[case::more_grants(ConsensusStrategy::default(), get_voters(2, 1, 0), true)]
#[case::abstain(ConsensusStrategy::default(), get_voters(0, 0, 1), false)]
#[case::equal(ConsensusStrategy::default(), get_voters(2, 2, 0), true)]
#[case::equal_and_abstain(ConsensusStrategy::default(), get_voters(2, 2, 1), true)]
#[case::abstain_allowed(
    ConsensusStrategy::new(AllAbstain::Allow, true),
    get_voters(0, 0, 1),
    true
)]
#[case::equal_denied(
    ConsensusStrategy::new(AllAbstain::Deny, false),
    get_voters(2, 2, 0),
    false
)]
#[case::equal_denied_and_abstain(
    ConsensusStrategy::new(AllAbstain::Deny, false),
    get_voters(2, 2, 1),
    false
)]
fn consensus_testDecide(
    #[case] strategy: ConsensusStrategy,
    #[case] voters: Vec<i32>,
    #[case] expected: bool,
) {
    test_decide(Box::new(strategy), voters, expected);
}

#[rstest]
#[case::grant_first(AllAbstain::Deny, vec![ACCESS_ABSTAIN, ACCESS_GRANTED, ACCESS_DENIED, ACCESS_DENIED], true)]
#[case::deny_first(AllAbstain::Deny, vec![ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, ACCESS_GRANTED], false)]
#[case::abstain(AllAbstain::Deny, get_voters(0, 0, 2), false)]
#[case::abstain_allowed(AllAbstain::Allow, get_voters(0, 0, 2), true)]
fn priority_testDecide(
    #[case] all_abstain: AllAbstain,
    #[case] voters: Vec<i32>,
    #[case] expected: bool,
) {
    test_decide(
        Box::new(PriorityStrategy::new(all_abstain)),
        voters,
        expected,
    );
}

#[rstest]
#[case::grant(AllAbstain::Deny, get_voters(1, 0, 0), true)]
#[case::grant_and_abstain(AllAbstain::Deny, get_voters(1, 0, 1), true)]
#[case::grant_and_deny(AllAbstain::Deny, get_voters(1, 1, 0), false)]
#[case::abstain(AllAbstain::Deny, get_voters(0, 0, 2), false)]
#[case::abstain_allowed(AllAbstain::Allow, get_voters(0, 0, 2), true)]
fn unanimous_testDecide(
    #[case] all_abstain: AllAbstain,
    #[case] voters: Vec<i32>,
    #[case] expected: bool,
) {
    test_decide(
        Box::new(UnanimousStrategy::new(all_abstain)),
        voters,
        expected,
    );
}
