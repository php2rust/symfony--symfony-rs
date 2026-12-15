//! Port of Symfony\Component\Security\Http\EntryPoint\AuthenticationEntryPointInterface.php
//! and EntryPoint\Exception\NotAnEntryPointException.php: what starts the
//! authentication of a request that needs it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EntryPoint/AuthenticationEntryPointInterface.php EntryPoint/Exception/NotAnEntryPointException.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php_value::{Object, PhpArray, PhpObject, Value};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;

/// `interface AuthenticationEntryPointInterface`.
pub trait AuthenticationEntryPointInterface: Send + Sync {
    /// `start($request, $authException)`: a response that asks the user
    /// to start authentication (a redirect to a login form, a 401...).
    ///
    /// # Errors
    ///
    /// [`NotAnEntryPointException`] for an authenticator that is not an
    /// entry point, or what the entry point throws.
    fn start(
        &self,
        request: &RequestHandle,
        auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable>;
}

/// `NotAnEntryPointException::class`.
pub const NOT_AN_ENTRY_POINT_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Http\\EntryPoint\\Exception\\NotAnEntryPointException";

/// `class NotAnEntryPointException extends \RuntimeException`: thrown by
/// an authenticator that is not an entry point.
#[derive(Debug, Clone, Default)]
pub struct NotAnEntryPointException {
    /// `getMessage()`.
    pub message: String,
}

impl fmt::Display for NotAnEntryPointException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for NotAnEntryPointException {}

/// An entry point of a class of the application (a service that
/// implements `AuthenticationEntryPointInterface`, not an authenticator)
/// as a PHP object: its class and interfaces, and the entry point.
pub struct EntryPointObject {
    class: String,
    interfaces: Vec<String>,
    entry_point: Arc<dyn AuthenticationEntryPointInterface>,
}

impl fmt::Debug for EntryPointObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("EntryPointObject")
            .field(&self.class)
            .finish()
    }
}

impl PhpObject for EntryPointObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(ENTRY_POINT_INTERFACE)
            || self
                .interfaces
                .iter()
                .any(|i| i.eq_ignore_ascii_case(class))
    }
}

/// `AuthenticationEntryPointInterface::class`.
pub const ENTRY_POINT_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\EntryPoint\\AuthenticationEntryPointInterface";

impl EntryPointObject {
    /// The entry point `entry_point` of the class `class`, which also
    /// implements `interfaces`, as a PHP value.
    pub fn value(
        class: impl Into<String>,
        interfaces: Vec<String>,
        entry_point: Arc<dyn AuthenticationEntryPointInterface>,
    ) -> Value {
        Value::Object(Arc::new(Self {
            class: class.into(),
            interfaces,
            entry_point,
        }))
    }

    /// The entry point a PHP value holds, when it is one.
    pub fn of(value: &Value) -> Option<Arc<dyn AuthenticationEntryPointInterface>> {
        let Value::Object(object) = value else {
            return None;
        };
        let object: Object = Arc::clone(object);
        let any: Arc<dyn Any + Send + Sync> = object;
        any.downcast::<Self>()
            .ok()
            .map(|object| Arc::clone(&object.entry_point))
    }
}
