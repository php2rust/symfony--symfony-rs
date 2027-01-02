//! The run-time constructors of `console.php`'s messenger services:
//! `console.messenger.application` (this bundle's [`Application`] over
//! the `kernel` service, with its `setAutoExit(false)` call) and
//! `console.messenger.execute_command_handler` (console's
//! `RunCommandMessageHandler` over that application).
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_console::ConsoleError;
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::bundle_support::service::{add_class, typed_argument};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_error_handler::command::error_dump_command::{
    EntrypointLookupInterface, ErrorDumpCommand, ServicesResetterInterface,
};
use symfony_event_dispatcher::dependency_injection::{CallableObject, declare_subscriber};
use symfony_http_kernel::services::{ERROR_RENDERER_INTERFACE, ErrorRendererObject};
use symfony_messenger::dependency_injection::services::HandlerObject;
use symfony_messenger::exception::Throwable;
use symfony_messenger::run_command::{RunCommandMessage, RunCommandMessageHandler};
use symfony_validator::console_question::ValidateQuestionInputListener;
use symfony_validator::dependency_injection::validator_services::ValidatorObject;

use super::Application;
use crate::filesystem_services::{FILESYSTEM, filesystem_of};

/// `Application::class`.
pub const APPLICATION: &str = "Symfony\\Bundle\\FrameworkBundle\\Console\\Application";
/// `ErrorDumpCommand::class`.
pub const ERROR_DUMP_COMMAND: &str = "Symfony\\Component\\ErrorHandler\\Command\\ErrorDumpCommand";
/// `RunCommandMessageHandler::class`.
pub const RUN_COMMAND_MESSAGE_HANDLER: &str =
    "Symfony\\Component\\Console\\Messenger\\RunCommandMessageHandler";

/// The application service: `setAutoExit($boolean)`. The handler that
/// receives it takes the application.
pub struct ApplicationObject(Mutex<Option<Application>>);

impl fmt::Debug for ApplicationObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ApplicationObject").finish_non_exhaustive()
    }
}

impl ApplicationObject {
    /// The application `application` as a PHP value.
    pub fn value(application: Application) -> Value {
        Value::new_object(Self(Mutex::new(Some(application))))
    }

    /// The application of an application service value, taken out of it.
    pub fn take(value: &Value) -> Option<Application> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        object
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

impl PhpObject for ApplicationObject {
    fn class(&self) -> &str {
        APPLICATION
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        "Symfony\\Component\\Console\\Application".eq_ignore_ascii_case(class)
    }

    fn methods(&self) -> Vec<String> {
        vec!["setAutoExit".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("setAutoExit") {
            return None;
        }
        let mut application = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Some(match application.as_mut() {
            Some(application) => {
                application.set_auto_exit(arguments.first().is_some_and(Value::is_truthy));
                Ok(Value::Null)
            }
            None => Err(Thrown::new(
                "LogicException",
                "The application was given to a handler.",
                0,
            )),
        })
    }
}

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

fn type_error(method: &str, name: &str, expected: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{method}(): Argument #1 (${name}) must be of type {expected}, {} given",
            given.debug_type()
        ),
    )
}

/// `new Application($kernel)`.
fn new_application(arguments: &PhpArray) -> Result<Value> {
    let kernel = argument(arguments, 0, "kernel");
    let Some(kernel) = symfony_http_kernel::kernel::kernel_of(&kernel) else {
        return Err(type_error(
            &format!("{APPLICATION}::__construct"),
            "kernel",
            "Symfony\\Component\\HttpKernel\\KernelInterface",
            &kernel,
        ));
    };
    let application = Application::new(kernel).map_err(|e| {
        let thrown = e.into_thrown();
        Error::new(
            ErrorKind::Other(thrown.class.clone()),
            thrown.message.to_string_lossy().into_owned(),
        )
    })?;
    Ok(ApplicationObject::value(application))
}

/// `new RunCommandMessageHandler($application)`: a handler service whose
/// `__invoke($message)` runs the message's command line.
fn new_run_command_message_handler(arguments: &PhpArray) -> Result<Value> {
    let application = argument(arguments, 0, "application");
    let Some(application) = ApplicationObject::take(&application) else {
        return Err(type_error(
            &format!("{RUN_COMMAND_MESSAGE_HANDLER}::__construct"),
            "application",
            "Symfony\\Component\\Console\\Application",
            &application,
        ));
    };
    let handler = Mutex::new(RunCommandMessageHandler::new(application.into_base()));
    Ok(HandlerObject::value(
        RUN_COMMAND_MESSAGE_HANDLER,
        Arc::new(move |arguments: &[Value]| {
            let message = arguments
                .first()
                .and_then(Value::as_object)
                .and_then(|object| object.downcast_ref::<RunCommandMessage>().cloned());
            let Some(message) = message else {
                return Err(Arc::new(Thrown::new(
                    "TypeError",
                    format!(
                        "{RUN_COMMAND_MESSAGE_HANDLER}::__invoke(): Argument #1 ($message) must be of type {}, {} given",
                        RunCommandMessage::CLASS,
                        arguments
                            .first()
                            .map_or_else(|| "null".to_owned(), Value::debug_type)
                    ),
                    0,
                )) as Throwable);
            };
            let context = handler
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .invoke(&message)?;
            Ok(Value::new_object(context))
        }),
    ))
}

/// Adds `class` to `registry` with `constructor`, keeping what the
/// registry knows of it.
fn add(registry: &mut ClassRegistry, class: &str, constructor: fn(&PhpArray) -> Result<Value>) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of `Application` and
/// `RunCommandMessageHandler`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, APPLICATION, new_application);
    add(
        registry,
        RUN_COMMAND_MESSAGE_HANDLER,
        new_run_command_message_handler,
    );
    register_question_listener(registry);
    register_error_dump_command(registry);
}

/// `.console.validate_question_input_listener` (`new
/// ValidateQuestionInputListener($validator)`).
fn register_question_listener(registry: &mut ClassRegistry) {
    let class = ValidateQuestionInputListener::CLASS;
    add_class(registry, class, &[], |arguments| {
        let class = ValidateQuestionInputListener::CLASS;
        let validator = typed_argument(
            arguments,
            class,
            (0, "validator"),
            "Symfony\\Component\\Validator\\Validator\\ValidatorInterface",
            ValidatorObject::validator_of,
        )?;
        let listener = ValidateQuestionInputListener::new(validator);
        Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
    });
    declare_subscriber(
        registry,
        class,
        ValidateQuestionInputListener::get_subscribed_events(),
    );
}

/// `WebpackEncoreBundle`'s `EntrypointLookupInterface` service.
struct EntrypointLookup(Value);

impl EntrypointLookupInterface for EntrypointLookup {
    fn reset(&self) {
        if let Some(lookup) = self.0.as_object() {
            lookup.call_method("reset", &[]);
        }
    }
}

/// The `services_resetter` service.
struct ServicesResetter(Value);

impl ServicesResetterInterface for ServicesResetter {
    fn reset(&self) -> std::result::Result<(), ConsoleError> {
        match self
            .0
            .as_object()
            .and_then(|resetter| resetter.call_method("reset", &[]))
        {
            Some(Err(thrown)) => Err(ConsoleError::Thrown(thrown)),
            _ => Ok(()),
        }
    }
}

/// `console.command.error_dumper` (`new ErrorDumpCommand($filesystem,
/// $errorRenderer, $entrypointLookup, $servicesResetter)`).
fn register_error_dump_command(registry: &mut ClassRegistry) {
    add_class(registry, ERROR_DUMP_COMMAND, &[], |arguments| {
        let class = ERROR_DUMP_COMMAND;
        let filesystem = typed_argument(
            arguments,
            class,
            (0, "filesystem"),
            FILESYSTEM,
            filesystem_of,
        )?;
        let renderer = typed_argument(
            arguments,
            class,
            (1, "errorRenderer"),
            ERROR_RENDERER_INTERFACE,
            ErrorRendererObject::of,
        )?;
        let lookup = argument(arguments, 2, "entrypointLookup");
        let lookup = (!lookup.is_null())
            .then(|| Arc::new(EntrypointLookup(lookup)) as Arc<dyn EntrypointLookupInterface>);
        let resetter = argument(arguments, 3, "servicesResetter");
        let resetter = (!resetter.is_null())
            .then(|| Arc::new(ServicesResetter(resetter)) as Arc<dyn ServicesResetterInterface>);
        let command =
            ErrorDumpCommand::command(filesystem, renderer, lookup, resetter).map_err(|e| {
                let thrown = e.into_thrown();
                Error::new(
                    ErrorKind::Other(thrown.class.clone()),
                    thrown.message.to_string_lossy().into_owned(),
                )
            })?;
        Ok(SharedCommand::new(command).to_value())
    });
}
