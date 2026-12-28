//! `ConsoleEventsTest`: an application from a compiled container, whose
//! listeners `RegisterListenersPass` registered by event class (the
//! console's event aliases), with upstream's names and assertions.
//!
//! The fixture classes are class metadata with constructors:
//! `EventTraceSubscriber` (its static `getSubscribedEvents()` is the
//! metadata's return value) and `FailingCommand`. Upstream's `tearDown()`
//! resets PHP's signal handlers, which this test does not set.
//!
//! Upstream: symfony/console Tests/ConsoleEventsTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console_dependency_injection::application_object::application_of;
use symfony_console::application::SharedCommand;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::console_events::ALIASES;
use symfony_console::exception::ConsoleError;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::tester::application_tester::{ApplicationTester, RunOptions};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, InvalidBehavior};
use symfony_event_dispatcher::dependency_injection::{CallableObject, RegisterListenersPass};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};

const NS: &str = "Symfony\\Component\\Console\\Tests\\";
const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
const AS_COMMAND: &str = "Symfony\\Component\\Console\\Attribute\\AsCommand";
const EVENT_DISPATCHER: &str = "Symfony\\Component\\EventDispatcher\\EventDispatcher";
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";
const APPLICATION: &str = "Symfony\\Component\\Console\\Application";
const CONSOLE_COMMAND_EVENT: &str = "Symfony\\Component\\Console\\Event\\ConsoleCommandEvent";
const CONSOLE_ERROR_EVENT: &str = "Symfony\\Component\\Console\\Event\\ConsoleErrorEvent";
const CONSOLE_TERMINATE_EVENT: &str = "Symfony\\Component\\Console\\Event\\ConsoleTerminateEvent";

/// `EventTraceSubscriber`.
#[derive(Debug, Default)]
struct EventTraceSubscriber {
    /// `$observedEvents`.
    observed_events: Mutex<Vec<String>>,
}

impl EventTraceSubscriber {
    const CLASS: &str = "Symfony\\Component\\Console\\Tests\\EventTraceSubscriber";
}

impl Callable for EventTraceSubscriber {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            // $this->observedEvents[] = get_debug_type($event);
            "observe" => {
                self.observed_events
                    .lock()
                    .unwrap()
                    .push(event.class().to_owned());
                Ok(())
            }
            other => Err(UndefinedMethod::error(Self::CLASS, other)),
        }
    }
}

impl EventSubscriber for EventTraceSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        [
            CONSOLE_COMMAND_EVENT,
            CONSOLE_ERROR_EVENT,
            CONSOLE_TERMINATE_EVENT,
        ]
        .into_iter()
        .map(|event| (event, Subscription::Method("observe")))
        .collect()
    }
}

/// `FailingCommand`.
struct FailingCommand;

impl CommandHandler for FailingCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\FailingCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::new("fail"))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        Err(ConsoleError::Thrown(Thrown::new(
            "RuntimeException",
            "I failed. Sorry.",
            0,
        )))
    }
}

fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    php2rs_rustfony_console_dependency_injection::register_classes(&mut r);
    symfony_event_dispatcher::dependency_injection::register_classes(&mut r);
    symfony_dependency_injection::service_locator::register_classes(&mut r);
    symfony_dependency_injection::closure::register_classes(&mut r);

    // public static function getSubscribedEvents(): array
    let events = PhpArray::from_iter(
        [
            CONSOLE_COMMAND_EVENT,
            CONSOLE_ERROR_EVENT,
            CONSOLE_TERMINATE_EVENT,
        ]
        .into_iter()
        .map(|event| (Key::from(event), Value::from("observe"))),
    );
    r.add_class(
        ClassMetadata::class(EventTraceSubscriber::CLASS)
            .with_interfaces(&[EVENT_SUBSCRIBER_INTERFACE])
            .with_method(
                MethodMetadata::public("getSubscribedEvents")
                    .with_static(true)
                    .with_return_type("array")
                    .with_returns(Value::Array(events)),
            )
            .with_constructor(|_| {
                Ok(
                    CallableObject::subscriber(Arc::new(EventTraceSubscriber::default()))
                        .into_value(),
                )
            }),
    );

    let mut failing = ClassMetadata::class(&format!("{NS}FailingCommand"))
        .with_parent(COMMAND)
        .with_constructor(|_| {
            let command = Command::with_handler(FailingCommand, None)
                .map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
            Ok(SharedCommand::new(command).to_value())
        });
    failing.attributes = vec![AttributeMetadata {
        class: AS_COMMAND.to_owned(),
        arguments: php_array!["name" => "fail"],
    }];
    r.add_class(failing);
    Arc::new(r)
}

/// The events `$container->get('tracer')->observedEvents` holds.
fn observed_events(container: &Mutex<ContainerBuilder>) -> Vec<String> {
    let tracer = ContainerInterface::get(container, "tracer", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let object = tracer.as_object().unwrap();
    let callable = object.downcast_ref::<CallableObject>().unwrap();
    let subscriber = (&**callable.object() as &dyn Any)
        .downcast_ref::<EventTraceSubscriber>()
        .unwrap();
    subscriber.observed_events.lock().unwrap().clone()
}

#[test]
fn testEventAliases() -> Result<(), ConsoleError> {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    let aliases = PhpArray::from_iter(
        ALIASES
            .iter()
            .map(|(class, name)| (Key::from(*class), Value::from(*name))),
    );
    container
        .set_parameter("event_dispatcher.event_aliases", Value::Array(aliases))
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(RegisterListenersPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();

    container
        .register("event_dispatcher", Some(EVENT_DISPATCHER))
        .unwrap();
    container
        .register("tracer", Some(EventTraceSubscriber::CLASS))
        .unwrap()
        .set_public(true)
        .add_tag("kernel.event_subscriber", PhpArray::new());
    container
        .register("failing_command", Some(&format!("{NS}FailingCommand")))
        .unwrap();
    container
        .register("application", Some(APPLICATION))
        .unwrap()
        .set_public(true)
        .add_method_call("setAutoExit", php_array![0 => false], false)
        .unwrap()
        .add_method_call(
            "setDispatcher",
            php_array![0 => Value::from(Reference::new("event_dispatcher"))],
            false,
        )
        .unwrap()
        .add_method_call(
            "addCommand",
            php_array![0 => Value::from(Reference::new("failing_command"))],
            false,
        )
        .unwrap();

    container.compile(false).unwrap();
    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));

    let application =
        ContainerInterface::get(&*container, "application", InvalidBehavior::Exception)
            .unwrap()
            .unwrap();
    let mut tester = ApplicationTester::new(application_of(&application).unwrap());
    tester.run(php_array![0 => "fail"], RunOptions::default())?;

    assert_eq!(
        vec![
            CONSOLE_COMMAND_EVENT.to_owned(),
            CONSOLE_ERROR_EVENT.to_owned(),
            CONSOLE_TERMINATE_EVENT.to_owned(),
        ],
        observed_events(&container)
    );
    Ok(())
}
