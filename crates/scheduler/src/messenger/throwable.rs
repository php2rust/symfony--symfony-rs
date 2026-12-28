//! A scheduler exception as symfony/messenger passes a `\Throwable` on,
//! and back.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_messenger::exception::{Throwable, ThrowableInterface, downcast};

use crate::exception::Error;

/// A scheduler [`Error`] as a messenger [`Throwable`].
#[derive(Debug, Clone)]
pub struct SchedulerThrowable(pub Error);

impl SchedulerThrowable {
    /// The error as a [`Throwable`].
    pub fn throwable(error: Error) -> Throwable {
        Arc::new(Self(error))
    }

    /// A [`Throwable`] as a scheduler error: the scheduler error it holds,
    /// or an error of the throwable's class and message.
    pub fn error_of(throwable: &Throwable) -> Error {
        if let Some(Self(error)) = downcast::<Self>(throwable) {
            return error.clone();
        }
        Error::other(
            throwable.class(),
            throwable.message().to_string_lossy().into_owned(),
        )
    }
}

impl FlattenThrowable for SchedulerThrowable {
    fn class(&self) -> String {
        self.0.class_name().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }

    fn code(&self) -> Value {
        Value::Int(0)
    }
}

impl ThrowableInterface for SchedulerThrowable {
    fn class(&self) -> String {
        self.0.class_name().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }

    fn is_a(&self, class: &str) -> bool {
        self.0.instance_of(class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}
