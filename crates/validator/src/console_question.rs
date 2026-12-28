//! Port of Symfony\Component\Console\EventListener\ValidateQuestionInputListener.php,
//! and the validator for console questions with constraints
//! (`Question::setConstraints()`, `#[Ask(constraints: ...)]`): the console
//! crate cannot depend on this crate, so a question holds each constraint
//! as an opaque value this module makes ([`constraint`]) and validates.
//!
//! [`register`] installs `Validation::createValidator()` for a question
//! helper without a dispatcher; [`ValidateQuestionInputListener`] is the
//! subscriber a helper with a dispatcher reaches.
//!
//! Upstream: symfony/console EventListener/ValidateQuestionInputListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::console_events::QUESTION_ANSWERED;
use symfony_console::event::question_answered_event::QuestionAnsweredEvent;
use symfony_console::exception::ConsoleError;
use symfony_console::helper::question_helper::register_constraint_validator;
use symfony_console::question::question::Constraint;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};

use crate::constraint::ConstraintRef;
use crate::validation::create_validator;
use crate::validator::{Constraints, ValidatorInterface};

/// A constraint as a question's [`Constraint`].
pub fn constraint(constraint: ConstraintRef) -> Constraint {
    Arc::new(constraint)
}

/// The constraints a question holds, back as validator constraints.
///
/// # Errors
///
/// PHP's `TypeError` for a constraint this module did not make.
fn constraints_of(constraints: &[Constraint]) -> Result<Vec<ConstraintRef>, ConsoleError> {
    constraints
        .iter()
        .map(|c| {
            c.downcast_ref::<ConstraintRef>().cloned().ok_or_else(|| {
                ConsoleError::Thrown(php2rs_compatibility_tools::value::value::Thrown::new(
                    "TypeError",
                    "A question's constraint must be a Symfony\\Component\\Validator\\Constraint",
                    0,
                ))
            })
        })
        .collect()
}

/// `$validator->validate($value, $constraints)`: the violations' messages.
fn messages(
    validator: &dyn ValidatorInterface,
    value: &Value,
    constraints: &[Constraint],
) -> Result<Vec<String>, ConsoleError> {
    let list = validator
        .validate(
            value,
            Some(Constraints::List(constraints_of(constraints)?)),
            None,
        )
        .map_err(|e| ConsoleError::Thrown(e.to_thrown()))?;
    Ok(list
        .iter()
        .map(|violation| {
            violation
                .get_message()
                .to_php_string()
                .to_string_lossy()
                .into_owned()
        })
        .collect())
}

/// `Validation::createValidator()->validate($value, $constraints)`.
fn validate(value: &Value, constraints: &[Constraint]) -> Result<Vec<String>, ConsoleError> {
    messages(create_validator().as_ref(), value, constraints)
}

/// Installs `Validation::createValidator()` for the console's question
/// helpers that have no dispatcher.
pub fn register() {
    register_constraint_validator(validate);
}

/// `ValidateQuestionInputListener`: validates question answers with the
/// validator.
#[derive(Clone)]
pub struct ValidateQuestionInputListener {
    validator: Arc<dyn ValidatorInterface>,
}

impl std::fmt::Debug for ValidateQuestionInputListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ValidateQuestionInputListener")
            .finish_non_exhaustive()
    }
}

impl ValidateQuestionInputListener {
    /// `ValidateQuestionInputListener::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\EventListener\\ValidateQuestionInputListener";

    /// `new ValidateQuestionInputListener($validator)`.
    pub fn new(validator: Arc<dyn ValidatorInterface>) -> Self {
        Self { validator }
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            QUESTION_ANSWERED,
            Subscription::Method("onQuestionAnswered"),
        )]
    }

    /// `onQuestionAnswered($event)`.
    ///
    /// # Errors
    ///
    /// What the validator throws.
    pub fn on_question_answered(
        &self,
        event: &mut QuestionAnsweredEvent,
    ) -> Result<(), ConsoleError> {
        let violations = messages(self.validator.as_ref(), &event.value, &event.constraints)?;

        for violation in violations {
            event.add_violation(violation);
        }
        Ok(())
    }
}

impl Callable for ValidateQuestionInputListener {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onQuestionAnswered" => {
                let Some(event) = event.downcast_mut::<QuestionAnsweredEvent>() else {
                    return Err(Box::new(
                        php2rs_compatibility_tools::value::value::Thrown::new(
                            "TypeError",
                            format!(
                                "{}::onQuestionAnswered(): Argument #1 ($event) must be of type {}",
                                Self::CLASS,
                                QuestionAnsweredEvent::CLASS
                            ),
                            0,
                        ),
                    ));
                };
                self.on_question_answered(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            other => Err(UndefinedMethod::error(Self::CLASS, other)),
        }
    }
}

impl EventSubscriber for ValidateQuestionInputListener {
    /// `getSubscribedEvents()`.
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
