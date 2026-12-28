//! Port of Tests/Authorization/AccessDecisionManagerTest.php and the
//! strategy tests (Tests/Authorization/Strategy/*StrategyTest.php, over
//! `Test/AccessDecisionStrategyTestCase.php`).
//!
//! Upstream: symfony/security-core Tests/Authorization/AccessDecisionManagerTest.php Tests/Authorization/Strategy/AffirmativeStrategyTest.php Tests/Authorization/Strategy/ConsensusStrategyTest.php Tests/Authorization/Strategy/PriorityStrategyTest.php Tests/Authorization/Strategy/UnanimousStrategyTest.php Test/AccessDecisionStrategyTestCase.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_core::authentication::token::{NullToken, TokenRef};
use php2rs_rustfony_security_core::authorization::access_decision_manager::MultipleAttributes;
use php2rs_rustfony_security_core::authorization::strategy::{
    AccessDecisionStrategyInterface, AffirmativeStrategy, AllAbstain, ConsensusStrategy,
    PriorityStrategy, Results, UnanimousStrategy,
};
use php2rs_rustfony_security_core::authorization::voter::RoleVoter;
use php2rs_rustfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, Vote, VoterInterface,
};
use php2rs_rustfony_security_core::authorization::{
    AccessDecisionManager, AccessDecisionManagerInterface,
};
use php2rs_rustfony_security_core::exception::Error;
use rstest::rstest;
use symfony_deprecation_contracts::collect;

use crate::common::{ConcreteToken, same};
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

/// `[new RoleVoter()]` with `strategy`, asked about two roles.
#[rstest]
#[case::both(&["ROLE_ADMIN", "ROLE_AUDITOR"], true, true)]
#[case::admin(&["ROLE_ADMIN"], false, true)]
#[case::auditor(&["ROLE_AUDITOR"], false, true)]
#[case::neither(&["ROLE_USER"], false, false)]
fn testMultipleAttributesWithRoleVoter(
    #[case] roles: &[&str],
    #[case] unanimous: bool,
    #[case] others: bool,
) {
    let token = ConcreteToken::new(crate::common::roles(roles)).into_ref();
    let strategies: [(Box<dyn AccessDecisionStrategyInterface>, bool); 4] = [
        (Box::new(UnanimousStrategy::default()), unanimous),
        (Box::new(AffirmativeStrategy::default()), others),
        (Box::new(ConsensusStrategy::default()), others),
        (Box::new(PriorityStrategy::default()), others),
    ];
    for (strategy, expected) in strategies {
        let name = strategy.name();
        let manager =
            AccessDecisionManager::new(vec![Box::new(RoleVoter::default())], Some(strategy));

        let is_granted = manager
            .decide_with(
                &token,
                &attributes(&["ROLE_ADMIN", "ROLE_AUDITOR"]),
                &Value::Null,
                None,
                MultipleAttributes::Allow,
            )
            .unwrap();
        assert_eq!(expected, is_granted, "{name}");
    }
}

/// Grants access for `foo`, abstains otherwise, and records the
/// attributes of each call.
struct FooVoter(Arc<Mutex<Vec<Vec<Value>>>>);

impl VoterInterface for FooVoter {
    fn vote(
        &self,
        _: &TokenRef,
        _: &Value,
        attributes: &[Value],
        _: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        self.0.lock().unwrap().push(attributes.to_vec());
        let is_foo = matches!(attributes, [name] if name.identical(&Value::from("foo")));
        Ok(if is_foo {
            ACCESS_GRANTED
        } else {
            ACCESS_ABSTAIN
        })
    }

    fn name(&self) -> String {
        "MockObject_VoterInterface".to_owned()
    }
}

#[test]
fn testUnanimousStrategyAsksVotersAboutEachAttribute() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let manager = AccessDecisionManager::new(
        vec![Box::new(FooVoter(Arc::clone(&calls)))],
        Some(Box::new(UnanimousStrategy::default())),
    );

    let is_granted = manager
        .decide_with(
            &NullToken::new_ref(),
            &attributes(&["foo", "bar"]),
            &Value::from("subject"),
            None,
            MultipleAttributes::Allow,
        )
        .unwrap();

    assert!(is_granted);
    assert_eq!(
        "[[\"foo\"],[\"bar\"]]",
        json(calls.lock().unwrap().as_slice())
    );
}

#[test]
fn testUnanimousStrategyWithCacheableVoters() {
    let voter = MockVoter::cacheable(ACCESS_GRANTED, vec![true, false], true);
    let (asked, attribute_calls, type_calls) = (
        Arc::clone(&voter.votes),
        Arc::clone(&voter.attribute_calls),
        Arc::clone(&voter.type_calls),
    );
    let manager = AccessDecisionManager::new(
        vec![Box::new(voter)],
        Some(Box::new(UnanimousStrategy::default())),
    );

    let is_granted = manager
        .decide_with(
            &NullToken::new_ref(),
            &attributes(&["foo", "bar"]),
            &Value::from("bar"),
            None,
            MultipleAttributes::Allow,
        )
        .unwrap();

    assert!(is_granted);
    assert_eq!(["foo", "bar"], attribute_calls.lock().unwrap()[..]);
    assert_eq!(["string"], type_calls.lock().unwrap()[..]);
    let calls = asked.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(calls[0].subject.identical(&Value::from("bar")));
    assert_eq!("[[\"foo\"]]", json(&[calls[0].attributes.clone()]));
}

/// The attributes of each call, as JSON.
fn json(calls: &[Vec<Value>]) -> String {
    let names = |call: &Vec<Value>| {
        let names: Vec<String> = call
            .iter()
            .map(|a| format!("{:?}", a.to_php_string().unwrap().to_string_lossy()))
            .collect();
        format!("[{}]", names.join(","))
    };
    let calls: Vec<String> = calls.iter().map(names).collect();
    format!("[{}]", calls.join(","))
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

#[test]
fn testPassingMultipleAttributesIsDeprecated() {
    let voter = MockVoter::voting(ACCESS_GRANTED);
    let calls = Arc::clone(&voter.votes);
    let manager = AccessDecisionManager::new(vec![Box::new(voter)], None);

    let (granted, deprecations) = collect(|| {
        manager.decide_with(
            &NullToken::new_ref(),
            &attributes(&["ROLE_FOO", "ROLE_BAR"]),
            &Value::Null,
            None,
            MultipleAttributes::Allow,
        )
    });

    assert!(granted.unwrap());
    assert_eq!(1, calls.lock().unwrap().len());
    assert_eq!(1, deprecations.len());
    assert_eq!(
        "Since symfony/security-core 8.2: Passing more than one Security attribute to \"Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManager::decide()\" is deprecated, pass a single attribute instead. For an \"access_control\" rule, move the roles to \"allow_if\" or to the role hierarchy. The \"$allowMultipleAttributes\" argument will be removed in 9.0.",
        String::from_utf8_lossy(&deprecations[0].message)
    );
}

#[test]
fn testPassingASingleAttributeIsNotDeprecated() {
    let voter = MockVoter::voting(ACCESS_GRANTED);
    let calls = Arc::clone(&voter.votes);
    let manager = AccessDecisionManager::new(vec![Box::new(voter)], None);

    let (granted, deprecations) = collect(|| {
        manager.decide_with(
            &NullToken::new_ref(),
            &attributes(&["ROLE_FOO"]),
            &Value::Null,
            None,
            MultipleAttributes::Allow,
        )
    });

    assert!(granted.unwrap());
    assert_eq!(1, calls.lock().unwrap().len());
    assert_eq!(0, deprecations.len());
}
