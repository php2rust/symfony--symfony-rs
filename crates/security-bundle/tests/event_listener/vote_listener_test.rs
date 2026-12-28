//! Port of `Tests/EventListener/VoteListenerTest.php`.
//!
//! The partial mock of `TraceableAccessDecisionManager` is a real one:
//! outside a decision, `addVoterVote()` only keeps the voter, which
//! `getVoters()` gives.
//!
//! Upstream: symfony/security-bundle Tests/EventListener/VoteListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_bundle::event_listener::VoteListener;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authorization::voter::voter_interface::{
    ACCESS_GRANTED, Vote, VoterInterface,
};
use symfony_security_core::authorization::{
    AccessDecision, AccessDecisionManagerInterface, TraceableAccessDecisionManager,
};
use symfony_security_core::event::VoteEvent;

/// `createStub(VoterInterface::class)`.
struct StubVoter;

impl VoterInterface for StubVoter {
    fn vote(
        &self,
        _: &TokenRef,
        _: &Value,
        _: &[Value],
        _: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        Ok(0)
    }

    fn name(&self) -> String {
        "MockObject_VoterInterface".to_owned()
    }
}

/// The manager the traceable one decorates; never asked.
struct NoManager;

impl AccessDecisionManagerInterface for NoManager {
    fn decide(
        &self,
        _: &TokenRef,
        _: &[Value],
        _: &Value,
        _: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        unreachable!()
    }
}

#[test]
fn testOnVoterVote() {
    let voter: Arc<dyn VoterInterface> = Arc::new(StubVoter);

    let traceable_access_decision_manager =
        Arc::new(TraceableAccessDecisionManager::new(Arc::new(NoManager)));

    let sut = VoteListener::new(traceable_access_decision_manager.clone());
    sut.on_voter_vote(&VoteEvent::new(
        Arc::clone(&voter),
        Value::from("mysubject"),
        vec![Value::from("myattr1"), Value::from("myattr2")],
        ACCESS_GRANTED,
        Vec::new(),
    ));

    let voters = traceable_access_decision_manager.get_voters();
    assert_eq!(1, voters.len());
    assert!(Arc::ptr_eq(&voter, &voters[0]));
}
