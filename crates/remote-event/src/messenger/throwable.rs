//! A remote-event exception as symfony/messenger passes a `\Throwable` on.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_messenger::exception::{Throwable, ThrowableInterface};

use crate::exception::Exception;

/// A remote-event [`Exception`] as a messenger [`Throwable`].
#[derive(Debug, Clone)]
pub struct RemoteEventThrowable(pub Exception);

impl RemoteEventThrowable {
    /// The exception as a [`Throwable`].
    pub fn throwable(exception: Exception) -> Throwable {
        Arc::new(Self(exception))
    }
}

impl FlattenThrowable for RemoteEventThrowable {
    fn class(&self) -> String {
        self.0.class().name().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }
}

impl ThrowableInterface for RemoteEventThrowable {
    fn class(&self) -> String {
        self.0.class().name().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }

    fn code(&self) -> Value {
        Value::Int(0)
    }

    fn is_a(&self, class: &str) -> bool {
        self.0.is_a(class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}
