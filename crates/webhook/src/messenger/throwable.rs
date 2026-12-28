//! A webhook [`Error`] as symfony/messenger passes a `\Throwable` on.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_messenger::exception::{Throwable, ThrowableInterface, builtin_is_a};

use crate::exception::Error;

/// A webhook [`Error`] as a messenger [`Throwable`]; what the bus threw
/// stays as it is.
#[derive(Debug, Clone)]
pub struct WebhookThrowable(pub Error);

impl WebhookThrowable {
    /// The error as a [`Throwable`].
    pub fn throwable(error: Error) -> Throwable {
        match error {
            Error::Messenger(throwable) => throwable,
            error => Arc::new(Self(error)),
        }
    }

    fn class_name(&self) -> String {
        match &self.0 {
            Error::Webhook(e) => e.class().name().to_owned(),
            Error::HttpFoundation(e) => e.class().name().to_owned(),
            Error::Php(e) => e.class.clone(),
            Error::Bridge { class, .. } => class.clone(),
            Error::Messenger(e) => e.class(),
            Error::Matcher(_) | Error::HttpClient(_) | Error::Serializer(_) => {
                "Exception".to_owned()
            }
        }
    }
}

impl FlattenThrowable for WebhookThrowable {
    fn class(&self) -> String {
        self.class_name()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }
}

impl ThrowableInterface for WebhookThrowable {
    fn class(&self) -> String {
        self.class_name()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }

    fn code(&self) -> Value {
        Value::Int(0)
    }

    fn is_a(&self, class: &str) -> bool {
        match &self.0 {
            Error::Webhook(e) => e.is_a(class),
            Error::HttpFoundation(e) => e.is_a(class.trim_start_matches('\\')),
            Error::Messenger(e) => e.is_a(class),
            _ => builtin_is_a(&self.class_name(), class),
        }
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}
