//! A mailer exception as symfony/messenger passes a `\Throwable` on (what
//! `MessageHandler` throws), and back.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_messenger::exception::{Throwable, ThrowableInterface, downcast};

use crate::exception::{Class, Error};

/// A mailer [`Error`] as a messenger [`Throwable`].
#[derive(Debug, Clone)]
pub struct MailerThrowable(pub Error);

impl MailerThrowable {
    /// The error as a [`Throwable`].
    pub fn throwable(error: Error) -> Throwable {
        Arc::new(Self(error))
    }

    /// A [`Throwable`] as a mailer error: the error a handler threw, or an
    /// error of the throwable's class and message.
    pub fn error_of(throwable: &Throwable) -> Error {
        if let Some(Self(error)) = downcast::<Self>(throwable) {
            return error.clone();
        }
        Error::new(
            Class::Other(vec![throwable.class()]),
            String::from_utf8_lossy(throwable.message().as_bytes()).into_owned(),
        )
    }
}

impl FlattenThrowable for MailerThrowable {
    fn class(&self) -> String {
        self.0.class().name().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }

    fn code(&self) -> Value {
        Value::Int(self.0.code())
    }
}

impl ThrowableInterface for MailerThrowable {
    fn class(&self) -> String {
        self.0.class().name().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }

    fn code(&self) -> Value {
        Value::Int(self.0.code())
    }

    fn is_a(&self, class: &str) -> bool {
        self.0.is_a(class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}
