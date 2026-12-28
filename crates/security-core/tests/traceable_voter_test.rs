//! Port of Tests/Authorization/Voter/TraceableVoterTest.php.
//!
//! Upstream: symfony/security-core Tests/Authorization/Voter/TraceableVoterTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_core::authentication::token::NullToken;
use php2rs_rustfony_security_core::authorization::voter::traceable_voter::TraceableVoter;
use php2rs_rustfony_security_core::authorization::voter::voter_interface::{
    ACCESS_DENIED, CacheableVoterInterface, VoterInterface,
};
use php2rs_rustfony_security_core::event::VoteEvent;
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject, Throwable};

use crate::common::same;
use crate::mocks::MockVoter;

/// A dispatched event, as the mock saw it: the voter, the subject, the
/// attributes, the vote, the reasons, the event name.
type Dispatched = (
    Arc<dyn VoterInterface>,
    Value,
    Vec<Value>,
    i32,
    Vec<String>,
    Option<String>,
);

/// `createMock(EventDispatcherInterface::class)`.
#[derive(Default)]
struct MockDispatcher {
    calls: Mutex<Vec<Dispatched>>,
}

impl EventDispatcherInterface for MockDispatcher {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        event_name: Option<&str>,
    ) -> Result<(), Throwable> {
        let event = event.downcast_ref::<VoteEvent>().expect("a VoteEvent");
        self.calls.lock().unwrap().push((
            Arc::clone(event.get_voter()),
            event.get_subject().clone(),
            event.get_attributes().to_vec(),
            event.get_vote(),
            event.get_reasons().to_vec(),
            event_name.map(str::to_owned),
        ));
        Ok(())
    }
}

#[test]
fn testGetDecoratedVoterClass() {
    let voter: Arc<dyn VoterInterface> = Arc::new(MockVoter::default());

    let sut = TraceableVoter::new(Arc::clone(&voter), Arc::new(MockDispatcher::default()));
    assert!(same(&voter, sut.get_decorated_voter()));
}

#[test]
fn testVote() {
    let mock = Arc::new(MockVoter::voting(ACCESS_DENIED));
    let voter: Arc<dyn VoterInterface> = mock.clone();

    let event_dispatcher = Arc::new(MockDispatcher::default());
    let token = NullToken::new_ref();

    let sut = TraceableVoter::new(Arc::clone(&voter), event_dispatcher.clone());
    let result = sut
        .vote(
            &token,
            &Value::from("anysubject"),
            &[Value::from("attr1")],
            None,
        )
        .unwrap();

    let voter_calls = mock.votes.lock().unwrap();
    assert_eq!(1, voter_calls.len());
    assert!(same(voter_calls[0].token.as_ref().unwrap(), &token));
    assert!(voter_calls[0].subject.identical(&Value::from("anysubject")));
    assert!(voter_calls[0].attributes[0].identical(&Value::from("attr1")));

    let calls = event_dispatcher.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    let (event_voter, subject, attributes, vote, reasons, name) = &calls[0];
    assert!(same(&voter, event_voter));
    assert!(subject.identical(&Value::from("anysubject")));
    assert_eq!(1, attributes.len());
    assert!(attributes[0].identical(&Value::from("attr1")));
    assert_eq!(ACCESS_DENIED, *vote);
    assert_eq!(0, reasons.len());
    assert_eq!(Some("debug.security.authorization.vote"), name.as_deref());

    assert_eq!(ACCESS_DENIED, result);
}

#[test]
fn testSupportsAttributeOnCacheable() {
    let mock = Arc::new(MockVoter::cacheable(0, vec![false], true));

    let sut = TraceableVoter::new(mock.clone(), Arc::new(MockDispatcher::default()));

    assert!(!sut.supports_attribute("foo"));
    assert_eq!(
        vec!["foo".to_owned()],
        *mock.attribute_calls.lock().unwrap()
    );
}

#[test]
fn testSupportsTypeOnCacheable() {
    let mock = Arc::new(MockVoter::cacheable(0, vec![true], false));

    let sut = TraceableVoter::new(mock.clone(), Arc::new(MockDispatcher::default()));

    assert!(!sut.supports_type("foo"));
    assert_eq!(vec!["foo".to_owned()], *mock.type_calls.lock().unwrap());
}

#[test]
fn testSupportsAttributeOnNonCacheable() {
    let sut = TraceableVoter::new(
        Arc::new(MockVoter::default()),
        Arc::new(MockDispatcher::default()),
    );

    assert!(sut.supports_attribute("foo"));
}

#[test]
fn testSupportsTypeOnNonCacheable() {
    let sut = TraceableVoter::new(
        Arc::new(MockVoter::default()),
        Arc::new(MockDispatcher::default()),
    );

    assert!(sut.supports_type("foo"));
}
