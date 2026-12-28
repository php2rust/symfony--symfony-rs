//! Port of Tests/Authorization/TraceableAccessDecisionManagerTest.php.
//!
//! Upstream: symfony/security-core Tests/Authorization/TraceableAccessDecisionManagerTest.php Tests/Fixtures/DummyVoter.php

use std::sync::{Arc, Mutex, OnceLock, Weak};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_security_core::authentication::token::{NullToken, TokenRef};
use php2rs_rustfony_security_core::authorization::access_decision_manager::MultipleAttributes;
use php2rs_rustfony_security_core::authorization::strategy::{
    AccessDecisionStrategyInterface, UnanimousStrategy,
};
use php2rs_rustfony_security_core::authorization::traceable_access_decision_manager::{
    DecisionLog, TraceableAccessDecisionManager,
};
use php2rs_rustfony_security_core::authorization::voter::RoleVoter;
use php2rs_rustfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, Vote, VoterInterface,
};
use php2rs_rustfony_security_core::authorization::{
    AccessDecision, AccessDecisionManager, AccessDecisionManagerInterface,
};
use php2rs_rustfony_security_core::exception::{Class, Error};
use rstest::rstest;

use crate::common::{ConcreteToken, same, user_token};
use crate::mocks::MockVoter;

/// `Tests\Fixtures\DummyVoter`: a voter that abstains.
struct DummyVoter;

impl VoterInterface for DummyVoter {
    fn vote(
        &self,
        _token: &TokenRef,
        _subject: &Value,
        _attributes: &[Value],
        _vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        Ok(ACCESS_ABSTAIN)
    }

    fn name(&self) -> String {
        "Symfony\\Component\\Security\\Core\\Tests\\Fixtures\\DummyVoter".to_owned()
    }
}

/// The traceable manager a mock calls back, set once it exists.
type Sut = Arc<OnceLock<Weak<TraceableAccessDecisionManager>>>;

fn sut(sut: &Sut) -> Arc<TraceableAccessDecisionManager> {
    sut.get().and_then(Weak::upgrade).expect("the manager")
}

/// `createMock(AccessDecisionManagerInterface::class)` whose `decide()`
/// adds the votes to the traceable manager and returns `result`.
struct VotingManager {
    sut: Sut,
    votes: Vec<(Arc<dyn VoterInterface>, i32)>,
    result: bool,
    calls: Mutex<Vec<(Vec<Value>, Value)>>,
}

impl AccessDecisionManagerInterface for VotingManager {
    fn decide(
        &self,
        _token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        _access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.calls
            .lock()
            .unwrap()
            .push((attributes.to_vec(), object.clone()));
        let adm = sut(&self.sut);
        for (voter, vote) in &self.votes {
            adm.add_voter_vote(Arc::clone(voter), attributes, *vote, Vec::new());
        }

        Ok(self.result)
    }
}

/// An expected `voterDetails` entry: the voter, its attributes, its vote.
type Detail = (Arc<dyn VoterInterface>, Vec<Value>, i32);

/// `assertEquals($expected, $log)` for one entry.
fn assert_log(
    log: &DecisionLog,
    attributes: &[Value],
    object: &Value,
    details: &[Detail],
    result: bool,
) {
    assert_eq!(attributes.len(), log.attributes.len());
    for (expected, actual) in attributes.iter().zip(&log.attributes) {
        assert!(expected.identical(actual), "{expected:?} != {actual:?}");
    }
    assert!(
        object.identical(&log.object),
        "{object:?} != {:?}",
        log.object
    );
    assert_eq!(Some(result), log.result);
    assert_eq!(details.len(), log.voter_details.len());
    for ((voter, attributes, vote), detail) in details.iter().zip(&log.voter_details) {
        assert!(same(voter, &detail.voter));
        assert_eq!(attributes.len(), detail.attributes.len());
        for (expected, actual) in attributes.iter().zip(&detail.attributes) {
            assert!(expected.identical(actual));
        }
        assert_eq!(*vote, detail.vote);
        assert_eq!(0, detail.reasons.len());
    }
}

fn strings(values: &[&str]) -> Vec<Value> {
    values.iter().map(|v| Value::from(*v)).collect()
}

/// `provideObjectsAndLogs()`: attributes, object, the votes (by voter
/// 1 or 2), the result.
#[rstest]
#[case::granted(strings(&["ATTRIBUTE_1"]), Value::Null, vec![(1, ACCESS_GRANTED), (2, ACCESS_GRANTED)], true)]
#[case::two_attributes(strings(&["ATTRIBUTE_1", "ATTRIBUTE_2"]), Value::Bool(true), vec![(1, ACCESS_ABSTAIN), (2, ACCESS_GRANTED)], false)]
#[case::null_attribute(vec![Value::Null], Value::from("jolie string"), vec![(1, ACCESS_ABSTAIN), (2, ACCESS_DENIED)], false)]
#[case::int_attribute(vec![Value::Int(12)], Value::Int(12345), vec![], true)]
#[case::object_attribute(vec![StdClass::object(PhpArray::new())], resource(), vec![], true)]
#[case::array_object(strings(&["ATTRIBUTE_2"]), Value::Array(PhpArray::new()), vec![(1, ACCESS_ABSTAIN), (2, ACCESS_ABSTAIN)], false)]
#[case::float_attribute(vec![Value::Float(12.13)], StdClass::object(PhpArray::new()), vec![(1, ACCESS_DENIED), (2, ACCESS_DENIED)], false)]
fn testDecideLog(
    #[case] attributes: Vec<Value>,
    #[case] object: Value,
    #[case] votes: Vec<(usize, i32)>,
    #[case] result: bool,
) {
    let voters: [Arc<dyn VoterInterface>; 2] = [Arc::new(DummyVoter), Arc::new(DummyVoter)];
    let votes: Vec<(Arc<dyn VoterInterface>, i32)> = votes
        .into_iter()
        .map(|(voter, vote)| (Arc::clone(&voters[voter - 1]), vote))
        .collect();
    let token = NullToken::new_ref();
    let handle = Sut::default();
    let adm_mock = Arc::new(VotingManager {
        sut: Arc::clone(&handle),
        votes: votes.clone(),
        result,
        calls: Mutex::new(Vec::new()),
    });

    let adm = Arc::new(TraceableAccessDecisionManager::new(adm_mock.clone()));
    handle.set(Arc::downgrade(&adm)).ok();

    adm.decide(&token, &attributes, &object, None).unwrap();

    let calls = adm_mock.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(calls[0].1.identical(&object));
    let details: Vec<Detail> = votes
        .into_iter()
        .map(|(voter, vote)| (voter, attributes.clone(), vote))
        .collect();
    let log = adm.get_decision_log();
    assert_eq!(1, log.len());
    assert_log(&log[0], &attributes, &object, &details, result);
}

/// `fopen(__FILE__, 'r')`.
fn resource() -> Value {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/traceable_access_decision_manager_test.rs"
    );
    Value::Resource(
        php2rs_compatibility_tools::value::stream::fopen(file.as_bytes(), b"r")
            .expect("fopen")
            .expect("a stream"),
    )
}

/// The callback of a [`CallbackVoter`]: the voter, the token, the subject,
/// the attributes.
type VoteCallback =
    dyn Fn(&Arc<dyn VoterInterface>, &TokenRef, &Value, &[Value]) -> i32 + Send + Sync;

/// A `createStub(VoterInterface::class)` whose `vote()` is a callback.
struct CallbackVoter {
    vote: Box<VoteCallback>,
    this: Weak<Self>,
}

impl CallbackVoter {
    fn new(
        vote: impl Fn(&Arc<dyn VoterInterface>, &TokenRef, &Value, &[Value]) -> i32
        + Send
        + Sync
        + 'static,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            vote: Box::new(vote),
            this: this.clone(),
        })
    }
}

impl VoterInterface for CallbackVoter {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        _vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        let this: Arc<dyn VoterInterface> = self.this.upgrade().expect("the voter");
        Ok((self.vote)(&this, token, subject, attributes))
    }

    fn name(&self) -> String {
        "MockObject_VoterInterface".to_owned()
    }
}

/// A voter of the manager: the callback voter, shared.
struct Shared(Arc<CallbackVoter>);

impl VoterInterface for Shared {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        self.0.vote(token, subject, attributes, vote)
    }

    fn name(&self) -> String {
        self.0.name()
    }
}

fn contains(attributes: &[Value], attribute: &str) -> bool {
    attributes
        .iter()
        .any(|a| a.identical(&Value::from(attribute)))
}

/// Tests decision log returned when a voter call decide method of
/// `AccessDecisionManager`.
#[test]
fn testAccessDecisionManagerCalledByVoter() {
    let handle = Sut::default();

    let sut1 = Arc::clone(&handle);
    let voter1 = CallbackVoter::new(move |this, _token, _subject, attributes| {
        let vote = if contains(attributes, "attr1") {
            ACCESS_GRANTED
        } else {
            ACCESS_ABSTAIN
        };
        sut(&sut1).add_voter_vote(Arc::clone(this), attributes, vote, Vec::new());

        vote
    });

    let sut2 = Arc::clone(&handle);
    let voter2 = CallbackVoter::new(move |this, _token, subject, attributes| {
        let vote = if contains(attributes, "attr2") {
            if subject.is_null() {
                ACCESS_GRANTED
            } else {
                ACCESS_DENIED
            }
        } else {
            ACCESS_ABSTAIN
        };

        sut(&sut2).add_voter_vote(Arc::clone(this), attributes, vote, Vec::new());

        vote
    });

    let sut3 = Arc::clone(&handle);
    let voter3 = CallbackVoter::new(move |this, token, subject, attributes| {
        let vote = if contains(attributes, "attr2") && subject.is_truthy() {
            if sut(&sut3)
                .decide(token, attributes, &Value::Null, None)
                .unwrap()
            {
                ACCESS_GRANTED
            } else {
                ACCESS_DENIED
            }
        } else {
            ACCESS_ABSTAIN
        };

        sut(&sut3).add_voter_vote(Arc::clone(this), attributes, vote, Vec::new());

        vote
    });

    let adm = Arc::new(TraceableAccessDecisionManager::new(Arc::new(
        AccessDecisionManager::new(
            vec![
                Box::new(Shared(Arc::clone(&voter1))),
                Box::new(Shared(Arc::clone(&voter2))),
                Box::new(Shared(Arc::clone(&voter3))),
            ],
            None,
        ),
    )));
    handle.set(Arc::downgrade(&adm)).ok();

    let token = NullToken::new_ref();
    adm.decide(&token, &strings(&["attr1"]), &Value::Null, None)
        .unwrap();
    let obj = StdClass::object(PhpArray::new());
    adm.decide(&token, &strings(&["attr2"]), &obj, None)
        .unwrap();

    let voter1: Arc<dyn VoterInterface> = voter1;
    let voter2: Arc<dyn VoterInterface> = voter2;
    let voter3: Arc<dyn VoterInterface> = voter3;
    let log = adm.get_decision_log();
    assert_eq!(3, log.len());
    assert_log(
        &log[0],
        &strings(&["attr1"]),
        &Value::Null,
        &[(Arc::clone(&voter1), strings(&["attr1"]), ACCESS_GRANTED)],
        true,
    );
    assert_log(
        &log[1],
        &strings(&["attr2"]),
        &Value::Null,
        &[
            (Arc::clone(&voter1), strings(&["attr2"]), ACCESS_ABSTAIN),
            (Arc::clone(&voter2), strings(&["attr2"]), ACCESS_GRANTED),
        ],
        true,
    );
    assert_log(
        &log[2],
        &strings(&["attr2"]),
        &obj,
        &[
            (voter1, strings(&["attr2"]), ACCESS_ABSTAIN),
            (voter2, strings(&["attr2"]), ACCESS_DENIED),
            (voter3, strings(&["attr2"]), ACCESS_GRANTED),
        ],
        true,
    );
}

#[test]
fn testAFinishedAccessDecisionIsNotReused() {
    let adm = TraceableAccessDecisionManager::new(Arc::new(AccessDecisionManager::new(
        vec![Box::new(RoleVoter::default())],
        None,
    )));
    let token = user_token("john", &["ROLE_USER"]);

    let mut access_decision = AccessDecision::default();
    let role = strings(&["ROLE_USER"]);
    assert!(
        adm.decide(&token, &role, &Value::Null, Some(&mut access_decision))
            .unwrap()
    );
    let role = strings(&["ROLE_ADMIN"]);
    assert!(!adm.decide(&token, &role, &Value::Null, None).unwrap());

    assert!(access_decision.is_granted);
    assert_eq!(1, access_decision.votes.len());
}

/// A voter that votes as `voter` does and adds each vote to the traceable
/// manager.
struct LoggingVoter<V> {
    sut: Sut,
    /// The voter of the log entries.
    logged: Arc<dyn VoterInterface>,
    voter: V,
}

impl<V: VoterInterface> VoterInterface for LoggingVoter<V> {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        let result = self.voter.vote(token, subject, attributes, vote)?;
        let logged = Arc::clone(&self.logged);
        sut(&self.sut).add_voter_vote(logged, attributes, result, Vec::new());
        Ok(result)
    }

    fn name(&self) -> String {
        "MockObject_VoterInterface".to_owned()
    }
}

/// The traceable manager over one [`LoggingVoter`], and the voter of its
/// log entries.
fn logging_manager<V: VoterInterface + 'static>(
    voter: V,
    strategy: Option<Box<dyn AccessDecisionStrategyInterface>>,
) -> (Arc<TraceableAccessDecisionManager>, Arc<dyn VoterInterface>) {
    let handle = Sut::default();
    let logged: Arc<dyn VoterInterface> = Arc::new(DummyVoter);
    let voter = LoggingVoter {
        sut: Arc::clone(&handle),
        logged: Arc::clone(&logged),
        voter,
    };
    let adm = Arc::new(TraceableAccessDecisionManager::new(Arc::new(
        AccessDecisionManager::new(vec![Box::new(voter)], strategy),
    )));
    handle.set(Arc::downgrade(&adm)).unwrap();
    (adm, logged)
}

#[test]
fn testResetClearsTheDecisionLog() {
    let (adm, voter) = logging_manager(MockVoter::voting(ACCESS_GRANTED), None);
    let token = NullToken::new_ref();

    adm.decide(&token, &strings(&["attr1"]), &Value::Null, None)
        .unwrap();
    adm.reset();
    adm.decide(&token, &strings(&["attr2"]), &Value::Null, None)
        .unwrap();

    let log = adm.get_decision_log();
    assert_eq!(1, log.len());
    let attributes = strings(&["attr2"]);
    let details = [(Arc::clone(&voter), attributes.clone(), ACCESS_GRANTED)];
    assert_log(&log[0], &attributes, &Value::Null, &details, true);
    assert_eq!("affirmative", adm.get_strategy());
    assert!(adm.get_voters().iter().any(|v| same(v, &voter)));
}

#[test]
fn testUnanimousStrategyLogsVotesForEachAttribute() {
    let (adm, voter) = logging_manager(
        RoleVoter::default(),
        Some(Box::new(UnanimousStrategy::default())),
    );
    let token = ConcreteToken::new(crate::common::roles(&["ROLE_ADMIN"])).into_ref();
    let attributes = strings(&["ROLE_ADMIN", "ROLE_AUDITOR"]);

    let is_granted = adm
        .decide_with(
            &token,
            &attributes,
            &Value::Null,
            None,
            MultipleAttributes::Allow,
        )
        .unwrap();

    assert!(!is_granted);
    let log = adm.get_decision_log();
    assert_eq!(1, log.len());
    let details = [
        (Arc::clone(&voter), strings(&["ROLE_ADMIN"]), ACCESS_GRANTED),
        (voter, strings(&["ROLE_AUDITOR"]), ACCESS_DENIED),
    ];
    assert_log(&log[0], &attributes, &Value::Null, &details, false);
}

/// `createStub(AccessDecisionManagerInterface::class)`.
struct StubManager;

impl AccessDecisionManagerInterface for StubManager {
    fn decide(
        &self,
        _token: &TokenRef,
        _attributes: &[Value],
        _object: &Value,
        _access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        Ok(false)
    }
}

#[test]
fn testCustomAccessDecisionManagerReturnsEmptyStrategy() {
    let adm = TraceableAccessDecisionManager::new(Arc::new(StubManager));

    assert_eq!("-", adm.get_strategy());
}

#[test]
fn testThrowsExceptionWhenMultipleAttributesNotAllowed() {
    let access_decision_manager = AccessDecisionManager::new(Vec::new(), None);
    let traceable_access_decision_manager =
        TraceableAccessDecisionManager::new(Arc::new(access_decision_manager));

    let error = traceable_access_decision_manager
        .decide(
            &NullToken::new_ref(),
            &strings(&["attr1", "attr2"]),
            &Value::Null,
            None,
        )
        .unwrap_err();
    assert!(matches!(error.class, Class::InvalidArgument));
}

#[rstest]
#[case::one_refused(&["attr1"], MultipleAttributes::Refuse)]
#[case::one_allowed(&["attr1"], MultipleAttributes::Allow)]
#[case::three_allowed(&["attr1", "attr2", "attr3"], MultipleAttributes::Allow)]
fn testAllowMultipleAttributes(
    #[case] attributes: &[&str],
    #[case] allow_multiple_attributes: MultipleAttributes,
) {
    let access_decision_manager = AccessDecisionManager::new(Vec::new(), None);
    let traceable_access_decision_manager =
        TraceableAccessDecisionManager::new(Arc::new(access_decision_manager));

    let is_granted = traceable_access_decision_manager
        .decide_with(
            &NullToken::new_ref(),
            &strings(attributes),
            &Value::Null,
            None,
            allow_multiple_attributes,
        )
        .unwrap();

    assert!(!is_granted);
}
