//! symfony/lock's exceptions as messenger [`Throwable`]s (feature
//! `lock`): what `DeduplicateMiddleware` passes on when a lock cannot be
//! acquired.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_lock::Exception;

use super::{Throwable, ThrowableInterface};

/// A symfony/lock exception thrown through messenger.
#[derive(Debug, Clone)]
pub struct LockThrowable(pub Exception);

impl LockThrowable {
    /// The exception as a [`Throwable`].
    pub fn throwable(e: Exception) -> Throwable {
        Arc::new(Self(e))
    }
}

impl FlattenThrowable for LockThrowable {
    fn class(&self) -> String {
        self.0.class_name().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }

    fn code(&self) -> Value {
        Value::Int(self.0.code())
    }

    fn previous(&self) -> Option<Box<dyn FlattenThrowable + '_>> {
        self.0
            .previous()
            .map(|previous| Box::new(Self(previous.clone())) as Box<dyn FlattenThrowable>)
    }
}

impl ThrowableInterface for LockThrowable {
    fn class(&self) -> String {
        self.0.class_name().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }

    fn code(&self) -> Value {
        Value::Int(self.0.code())
    }

    fn previous(&self) -> Option<Throwable> {
        self.0.previous().cloned().map(Self::throwable)
    }

    fn is_a(&self, class: &str) -> bool {
        self.0.is_a(class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}
