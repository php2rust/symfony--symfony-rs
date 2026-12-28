//! Port of Messenger/ServiceCallMessage.php: a message that asks for a
//! service's method to be called.
//!
//! Upstream: symfony/scheduler Messenger/ServiceCallMessage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Value};

/// `ServiceCallMessage::class`.
pub const SERVICE_CALL_MESSAGE: &str =
    "Symfony\\Component\\Scheduler\\Messenger\\ServiceCallMessage";

/// `ServiceCallMessage` (`\Stringable`).
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceCallMessage {
    service_id: String,
    method: String,
    arguments: PhpArray,
}

impl ServiceCallMessage {
    pub const CLASS: &'static str = SERVICE_CALL_MESSAGE;

    /// `new ServiceCallMessage($serviceId, $method, $arguments)`; the
    /// method is `__invoke` by default.
    pub fn new(service_id: impl Into<String>, method: Option<&str>, arguments: PhpArray) -> Self {
        Self {
            service_id: service_id.into(),
            method: method.unwrap_or("__invoke").to_owned(),
            arguments,
        }
    }

    /// `getServiceId()`.
    pub fn get_service_id(&self) -> &str {
        &self.service_id
    }

    /// `getMethod()`.
    pub fn get_method(&self) -> &str {
        &self.method
    }

    /// `getArguments()`.
    pub const fn get_arguments(&self) -> &PhpArray {
        &self.arguments
    }

    /// The message as an [`Object`].
    pub fn into_object(self) -> Object {
        Arc::new(self)
    }
}

impl PhpObject for ServiceCallMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        let private = |name: &str| format!("\0{}\0{name}", Self::CLASS);
        properties.insert(private("serviceId"), Value::from(self.service_id.as_str()));
        properties.insert(private("method"), Value::from(self.method.as_str()));
        properties.insert(private("arguments"), Value::Array(self.arguments.clone()));
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        let method = if self.method == "__invoke" {
            String::new()
        } else {
            format!("::{}", self.method)
        };
        Some(PhpString::from(format!("@{}{method}", self.service_id)))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}
