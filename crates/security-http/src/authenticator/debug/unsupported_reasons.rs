//! Port of Symfony\Component\Security\Http\Authenticator\Debug\UnsupportedReasons.php:
//! collects the reasons why an authenticator did not support a request.
//!
//! When the profiler is enabled, an instance is in the
//! `UNSUPPORTED_REASONS` request attribute during an authenticator's
//! `supports()` call, so that the method can explain a negative answer
//! ([`UnsupportedReasons::add_to`]). The attribute is absent otherwise,
//! so this costs nothing in production.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Debug/UnsupportedReasons.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_http_foundation::request::Request;

use crate::security_request_attributes::SecurityRequestAttributes;

/// `UnsupportedReasons::class`.
pub const UNSUPPORTED_REASONS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Debug\\UnsupportedReasons";

/// `final class UnsupportedReasons`.
#[derive(Debug, Default)]
pub struct UnsupportedReasons {
    reasons: Mutex<Vec<String>>,
}

impl UnsupportedReasons {
    /// `add($reason)`.
    pub fn add(&self, reason: impl Into<String>) {
        self.reasons
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(reason.into());
    }

    /// `all()`.
    pub fn all(&self) -> Vec<String> {
        self.reasons
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `$request->attributes->get(SecurityRequestAttributes::UNSUPPORTED_REASONS)?->add($reason)`:
    /// `reason` is only made when a collector is there.
    pub fn add_to(request: &Request, reason: impl FnOnce() -> String) {
        let value = request
            .attributes()
            .get(SecurityRequestAttributes::UNSUPPORTED_REASONS, Value::Null);
        if let Some(reasons) = value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
        {
            reasons.add(reason());
        }
    }

    /// The collector as a PHP value.
    pub fn value(self: &Arc<Self>) -> Value {
        Value::Object(Arc::clone(self) as Arc<dyn PhpObject>)
    }
}

impl PhpObject for UnsupportedReasons {
    fn class(&self) -> &str {
        UNSUPPORTED_REASONS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["add".to_owned(), "all".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "add" => {
                let reason = arguments.first().and_then(Value::to_php_string);
                self.add(reason.unwrap_or_default().to_string_lossy());
                Some(Ok(Value::Null))
            }
            "all" => Some(Ok(Value::Array(PhpArray::list(
                self.all().into_iter().map(Value::from),
            )))),
            _ => None,
        }
    }
}
