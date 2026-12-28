//! Port of Messenger/ServiceCallMessageHandler.php: the handler that
//! calls a service's method for a [`ServiceCallMessage`].
//!
//! Upstream: symfony/scheduler Messenger/ServiceCallMessageHandler.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value, args};

use super::ServiceCallMessage;

/// The services a [`ServiceCallMessageHandler`] calls
/// (`Psr\Container\ContainerInterface::get()`): the service, or what
/// the container throws for an id it does not have.
pub type Services = Arc<dyn Fn(&str) -> Result<Object, Thrown> + Send + Sync>;

/// `ServiceCallMessageHandler`.
pub struct ServiceCallMessageHandler {
    service_locator: Services,
}

impl fmt::Debug for ServiceCallMessageHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceCallMessageHandler")
            .finish_non_exhaustive()
    }
}

impl ServiceCallMessageHandler {
    /// `ServiceCallMessageHandler::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Scheduler\\Messenger\\ServiceCallMessageHandler";

    /// `new ServiceCallMessageHandler($serviceLocator)`.
    pub fn new(service_locator: Services) -> Self {
        Self { service_locator }
    }

    /// `__invoke($message)`: `$this->serviceLocator->get($serviceId)
    /// ->{$method}(...$arguments)`.
    ///
    /// # Errors
    ///
    /// What the method throws, or what the locator throws for a service
    /// it does not have.
    pub fn invoke(&self, message: &ServiceCallMessage) -> Result<Value, Thrown> {
        let service = (self.service_locator)(message.get_service_id())?;
        call(&service, message.get_method(), message.get_arguments())
    }
}

/// `$object->{$method}(...$arguments)`: integer keys are positional
/// arguments, string keys named ones (bound to the method's parameters).
/// A method the object does not have goes to its `__call($name,
/// $arguments)`, which receives the arguments with their keys.
///
/// # Errors
///
/// What the method throws, or PHP's `Error` for an undefined method.
pub fn call(object: &Object, method: &str, arguments: &PhpArray) -> Result<Value, Thrown> {
    let named = arguments.keys().any(|key| matches!(key, Key::Str(_)));
    let declared = object
        .methods()
        .iter()
        .any(|m| m.eq_ignore_ascii_case(method));
    let magic = |object: &Object| {
        object.call_method(
            "__call",
            &[Value::from(method), Value::Array(arguments.clone())],
        )
    };
    let result = if named && declared {
        let function = format!("{}::{method}", object.class());
        let Some(parameters) = object.method_parameters(method) else {
            return Err(Thrown::new(
                "Error",
                format!("Unknown named parameter ${}", first_name(arguments)),
                0,
            ));
        };
        let values = args::bind(&function, &parameters, arguments)?;
        object.call_method(method, &values)
    } else if named || !declared {
        magic(object).or_else(|| {
            (!named).then(|| {
                let values: Vec<Value> = arguments.values().cloned().collect();
                object.call_method(method, &values)
            })?
        })
    } else {
        let values: Vec<Value> = arguments.values().cloned().collect();
        object.call_method(method, &values)
    };
    result.unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", object.class()),
            0,
        ))
    })
}

/// The first named argument's name.
fn first_name(arguments: &PhpArray) -> String {
    arguments
        .keys()
        .find_map(|key| match key {
            Key::Str(name) => Some(name.to_string_lossy().into_owned()),
            Key::Int(_) => None,
        })
        .unwrap_or_default()
}
