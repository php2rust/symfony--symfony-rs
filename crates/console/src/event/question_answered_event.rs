//! Port of Symfony\Component\Console\Event\QuestionAnsweredEvent.php: the
//! event a question helper with a dispatcher dispatches to validate an
//! answer against the question's constraints.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Event/QuestionAnsweredEvent.php

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::question::question::Constraint;

/// `QuestionAnsweredEvent`.
pub struct QuestionAnsweredEvent {
    base: Event,
    /// `$value`.
    pub value: Value,
    /// `$constraints`.
    pub constraints: Vec<Constraint>,
    violations: Vec<String>,
}

impl std::fmt::Debug for QuestionAnsweredEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QuestionAnsweredEvent")
            .field("value", &self.value)
            .field("violations", &self.violations)
            .finish_non_exhaustive()
    }
}

impl QuestionAnsweredEvent {
    /// `QuestionAnsweredEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Event\\QuestionAnsweredEvent";

    /// `new QuestionAnsweredEvent($value, $constraints)`.
    pub fn new(value: Value, constraints: Vec<Constraint>) -> Self {
        Self {
            base: Event::new(),
            value,
            constraints,
            violations: Vec::new(),
        }
    }

    /// `addViolation($message)`.
    pub fn add_violation(&mut self, message: impl Into<String>) {
        self.violations.push(message.into());
    }

    /// `getViolations()`.
    pub fn get_violations(&self) -> &[String] {
        &self.violations
    }

    /// `hasViolations()`.
    pub fn has_violations(&self) -> bool {
        !self.violations.is_empty()
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.base.stop_propagation();
    }
}

impl EventObject for QuestionAnsweredEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.base.is_propagation_stopped()
    }
}
