//! `ValidationFailedException`, what `ValidationMiddleware` throws, and
//! the errors of the validator as [`Throwable`]s.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Exception/ValidationFailedException.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpString};
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_validator::{ConstraintViolationList, Error as ValidatorError};

use super::messenger_exception::ExceptionClass;
use super::throwable::{Throwable, ThrowableInterface};
use crate::Envelope;

const NS: &str = "Symfony\\Component\\Messenger\\Exception\\";

/// `ValidationFailedException`.
#[derive(Debug, Clone)]
pub struct ValidationFailedException {
    violating_message: Object,
    violations: ConstraintViolationList,
    envelope: Option<Envelope>,
    message: PhpString,
}

impl ValidationFailedException {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Exception\\ValidationFailedException";

    /// `new ValidationFailedException($violatingMessage, $violations,
    /// $envelope)`.
    pub fn new(
        violating_message: Object,
        violations: ConstraintViolationList,
        envelope: Option<Envelope>,
    ) -> Self {
        let message = PhpString::from(format!(
            "Message of type \"{}\" failed validation.",
            violating_message.class()
        ));
        Self {
            violating_message,
            violations,
            envelope,
            message,
        }
    }

    /// `getViolatingMessage()`.
    pub const fn get_violating_message(&self) -> &Object {
        &self.violating_message
    }

    /// `getViolations()`.
    pub const fn get_violations(&self) -> &ConstraintViolationList {
        &self.violations
    }

    /// `getEnvelope()`.
    pub const fn get_envelope(&self) -> Option<&Envelope> {
        self.envelope.as_ref()
    }

    /// The exception as a [`Throwable`].
    pub fn into_throwable(self) -> Throwable {
        Arc::new(self)
    }
}

impl ThrowableInterface for ValidationFailedException {
    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if let Some(short) = class.strip_prefix(NS) {
            return matches!(
                short,
                "ValidationFailedException"
                    | "RuntimeException"
                    | "ExceptionInterface"
                    | "EnvelopeAwareExceptionInterface"
            );
        }
        ExceptionClass::Runtime.is_a(class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

impl FlattenThrowable for ValidationFailedException {
    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }
}

/// What the validator threw, as a [`Throwable`].
#[derive(Debug, Clone)]
pub struct ValidatorException(pub ValidatorError);

impl ValidatorException {
    /// The error as a [`Throwable`].
    pub fn throwable(error: ValidatorError) -> Throwable {
        Arc::new(Self(error))
    }
}

impl ThrowableInterface for ValidatorException {
    fn class(&self) -> String {
        self.0.class_name()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message.as_str())
    }

    fn previous(&self) -> Option<Throwable> {
        self.0
            .previous
            .as_ref()
            .map(|previous| Self::throwable((**previous).clone()))
    }

    fn is_a(&self, class: &str) -> bool {
        self.0.is_a(class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

impl FlattenThrowable for ValidatorException {
    fn class(&self) -> String {
        self.0.class_name()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message.as_str())
    }
}
