//! Port of Symfony\Component\Workflow\EventListener\AuditTrailListener.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow EventListener/AuditTrailListener.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};

use crate::event::{Event, workflow_event};

pub struct AuditTrailListener {
    logger: Arc<dyn LoggerInterface>,
}

impl AuditTrailListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Workflow\\EventListener\\AuditTrailListener";

    pub fn new(logger: Arc<dyn LoggerInterface>) -> Self {
        Self { logger }
    }

    fn subject_class(event: &Event) -> &str {
        php2rs_compatibility_tools::value::value::debug_class_name(event.get_subject().class())
    }

    /// `onLeave($event)`.
    pub fn on_leave(&self, event: &Event) {
        let Some(transition) = event.get_transition() else {
            return;
        };
        for arc in transition.froms() {
            self.logger.info(
                &format!(
                    "Leaving \"{}\" for subject of class \"{}\" in workflow \"{}\".",
                    arc.place,
                    Self::subject_class(event),
                    event.get_workflow_name()
                ),
                Vec::new(),
            );
        }
    }

    /// `onTransition($event)`.
    pub fn on_transition(&self, event: &Event) {
        let Some(transition) = event.get_transition() else {
            return;
        };
        self.logger.info(
            &format!(
                "Transition \"{}\" for subject of class \"{}\" in workflow \"{}\".",
                transition.get_name(),
                Self::subject_class(event),
                event.get_workflow_name()
            ),
            Vec::new(),
        );
    }

    /// `onEnter($event)`.
    pub fn on_enter(&self, event: &Event) {
        let Some(transition) = event.get_transition() else {
            return;
        };
        for arc in transition.tos() {
            self.logger.info(
                &format!(
                    "Entering \"{}\" for subject of class \"{}\" in workflow \"{}\".",
                    arc.place,
                    Self::subject_class(event),
                    event.get_workflow_name()
                ),
                Vec::new(),
            );
        }
    }
}

impl Callable for AuditTrailListener {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        let Some(event) = workflow_event(event) else {
            return Err(format!(
                "{}::{method}(): Argument #1 ($event) must be of type Symfony\\Component\\Workflow\\Event\\Event, {} given",
                Self::CLASS,
                event.class()
            )
            .into());
        };
        match method {
            "onLeave" => self.on_leave(event),
            "onTransition" => self.on_transition(event),
            "onEnter" => self.on_enter(event),
            other => return Err(UndefinedMethod::error(Self::CLASS, other)),
        }
        Ok(())
    }
}

impl EventSubscriber for AuditTrailListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![
            ("workflow.leave", Subscription::Prioritized("onLeave", 0)),
            (
                "workflow.transition",
                Subscription::Prioritized("onTransition", 0),
            ),
            ("workflow.enter", Subscription::Prioritized("onEnter", 0)),
        ]
    }
}
