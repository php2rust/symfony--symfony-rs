//! Port of Symfony\Bundle\SecurityBundle\EventListener\VoteListener.php:
//! tells the traceable access decision manager the vote of each voter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle EventListener/VoteListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_kernel::exception::{PhpClass, PhpException};
use symfony_security_core::authorization::TraceableAccessDecisionManager;
use symfony_security_core::event::VoteEvent;

/// `VoteListener::class`.
pub const VOTE_LISTENER: &str = "Symfony\\Bundle\\SecurityBundle\\EventListener\\VoteListener";

/// `class VoteListener implements EventSubscriberInterface`.
pub struct VoteListener {
    traceable_access_decision_manager: Arc<TraceableAccessDecisionManager>,
}

impl VoteListener {
    /// `new VoteListener($traceableAccessDecisionManager)`.
    pub fn new(traceable_access_decision_manager: Arc<TraceableAccessDecisionManager>) -> Self {
        Self {
            traceable_access_decision_manager,
        }
    }

    /// `onVoterVote($event)`.
    pub fn on_voter_vote(&self, event: &VoteEvent) {
        self.traceable_access_decision_manager.add_voter_vote(
            Arc::clone(event.get_voter()),
            event.get_attributes(),
            event.get_vote(),
            event.get_reasons().to_vec(),
        );
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            "debug.security.authorization.vote",
            Subscription::Method("onVoterVote"),
        )]
    }
}

impl Callable for VoteListener {
    fn class(&self) -> &'static str {
        VOTE_LISTENER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onVoterVote" => match event.downcast_ref::<VoteEvent>() {
                Some(event) => {
                    self.on_voter_vote(event);
                    Ok(())
                }
                None => Err(Box::new(
                    PhpException::new(
                        PhpClass::TypeError,
                        format!(
                            "{VOTE_LISTENER}::onVoterVote(): Argument #1 ($event) must be of type {}",
                            VoteEvent::CLASS
                        ),
                    )
                    .throwable(),
                )),
            },
            other => Err(UndefinedMethod::error(VOTE_LISTENER, other)),
        }
    }
}

impl EventSubscriber for VoteListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
