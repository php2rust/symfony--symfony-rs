//! A console `Application` as a container service: `new
//! Application($name, $version, $container)` from a container's
//! arguments, and the methods a definition's method calls make on it
//! (`setAutoExit()`, `setDispatcher()`, `addCommand()`).
//!
//! The object holds the application's handle, so the application a
//! caller takes back out of the container ([`application_of`]) is the
//! one the method calls changed.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::array::Key;
use php_value::value::{PhpObject, Thrown};
use php_value::{PhpArray, Value};
use symfony_console::application::{Application, ApplicationHandle, SharedCommand};
use symfony_console::command::invokable_command::APPLICATION;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::container_of;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_event_dispatcher::dependency_injection::dispatcher_of;

use crate::application_container::SymfonyContainer;

const CONTAINER_INTERFACE: &str = "Psr\\Container\\ContainerInterface";
const EVENT_DISPATCHER_INTERFACE: &str =
    "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface";
const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";

/// An `Application` object.
#[derive(Clone)]
pub struct ApplicationObject(ApplicationHandle);

impl std::fmt::Debug for ApplicationObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApplicationObject").finish_non_exhaustive()
    }
}

/// The application an `Application` value is.
pub fn application_of(value: &Value) -> Option<Application> {
    value
        .as_object()?
        .downcast_ref::<ApplicationObject>()
        .map(|object| object.0.application())
}

/// `Application::$method(): Argument #1 (...) must be of type ...`.
fn type_error(method: &str, parameter: &str, class: &str, given: &Value) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{APPLICATION}::{method}(): Argument #1 (${parameter}) must be of type {class}, {} given",
            given.debug_type()
        ),
        0,
    )
}

impl PhpObject for ApplicationObject {
    fn class(&self) -> &str {
        APPLICATION
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        APPLICATION.eq_ignore_ascii_case(class)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = arguments.first().cloned().unwrap_or(Value::Null);
        let mut application = self.0.application();
        let result = match name.to_ascii_lowercase().as_str() {
            "setautoexit" => {
                application.set_auto_exit(argument.is_truthy());
                Ok(Value::Null)
            }
            "setdispatcher" => match dispatcher_of(&argument) {
                Some(dispatcher) => {
                    application.set_dispatcher(dispatcher);
                    Ok(Value::Null)
                }
                None => Err(type_error(
                    "setDispatcher",
                    "dispatcher",
                    EVENT_DISPATCHER_INTERFACE,
                    &argument,
                )),
            },
            "addcommand" => match SharedCommand::from_value(&argument) {
                Some(command) => application
                    .add_command(command)
                    .map(|added| added.map_or(Value::Null, |c| c.to_value()))
                    .map_err(symfony_console::exception::ConsoleError::into_thrown),
                None => Err(type_error(
                    "addCommand",
                    "command",
                    &format!("callable|{COMMAND}"),
                    &argument,
                )),
            },
            _ => return None,
        };
        Some(result)
    }
}

/// `new Application($name = 'UNKNOWN', $version = 'UNKNOWN', $container =
/// null)`, from a container's arguments.
///
/// # Errors
///
/// A `TypeError` when the container is not a container of
/// symfony-dependency-injection.
pub fn construct(arguments: &PhpArray) -> Result<Value> {
    let argument = |name: &str, position: i64| {
        arguments
            .get(&Key::from(name))
            .or_else(|| arguments.get(&Key::Int(position)))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let string = |name: &str, position: i64| match argument(name, position) {
        Value::Null => "UNKNOWN".to_owned(),
        value => value
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
    };
    let (name, version) = (string("name", 0), string("version", 1));
    let application = match argument("container", 2) {
        Value::Null => Application::new(&name, &version),
        value => {
            let Some(container) = container_of(&value) else {
                return Err(Error::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{APPLICATION}::__construct(): Argument #3 ($container) must be of type ?{CONTAINER_INTERFACE}, {} given",
                        value.debug_type()
                    ),
                ));
            };
            SymfonyContainer::application(&name, &version, container as Arc<dyn ContainerInterface>)
        }
    };
    Ok(Value::new_object(ApplicationObject(
        application.handle().clone(),
    )))
}

/// `Application`'s constructor, for a container's class registry.
pub(crate) fn register_classes(registry: &mut ClassRegistry) {
    registry.add_class(ClassMetadata::class(APPLICATION).with_constructor(construct));
}
