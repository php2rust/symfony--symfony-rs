//! The run-time constructors of the handler of [`crate::ProcessBundle`]
//! (feature `dependency-injection`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_dependency_injection::bundle_support::service::{Service, add_class};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_process::exception::Error;
use symfony_process::messenger::{RunProcessMessage, RunProcessMessageHandler};

/// The exception `e` as PHP code catches it.
fn thrown(e: &Error) -> Thrown {
    Thrown::new(e.class_name(), e.message(), e.code())
}

/// `$handler($message)`.
fn invoke(arguments: &[Value]) -> Result<Value, Thrown> {
    let given = arguments.first().cloned().unwrap_or_default();
    let message = given
        .as_object()
        .and_then(|object| object.downcast_ref::<RunProcessMessage>());
    match message {
        Some(message) => RunProcessMessageHandler
            .invoke(message)
            .map(Value::new_object)
            .map_err(|e| thrown(&e)),
        None => Err(Thrown::new(
            "TypeError",
            format!(
                "{}::__invoke(): Argument #1 ($message) must be of type {}, {} given",
                RunProcessMessageHandler::CLASS,
                RunProcessMessage::CLASS,
                given.debug_type()
            ),
            0,
        )),
    }
}

/// Declares the constructor of `RunProcessMessageHandler` to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_class(registry, RunProcessMessageHandler::CLASS, &[], |_| {
        Ok(
            Service::new(RunProcessMessageHandler::CLASS, RunProcessMessageHandler)
                .with_methods(&["__invoke"], |_, _, arguments| Some(invoke(arguments)))
                .into_value(),
        )
    });
}
