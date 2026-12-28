//! Port of Symfony\Bundle\FrameworkBundle\Tests\EventListener\ConsoleLocaleListenerTest.php.
//!
//! PHP's default locale is per thread here, and each test has a thread of
//! its own.
//!
//! Upstream: symfony/framework-bundle Tests/EventListener/ConsoleLocaleListenerTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::value::{Handle, PhpArray};
use php2rs_rustfony_framework_bundle::event_listener::console_locale_listener::ConsoleLocaleListener;
use symfony_console::application::SharedCommand;
use symfony_console::command::command::Command;
use symfony_console::event::console_command_event::ConsoleCommandEvent;
use symfony_console::event::console_event::ConsoleEvent;
use symfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use symfony_console::event::event_output::EventOutput;
use symfony_console::input::input::Input;
use symfony_console::output::null_output::NullOutput;
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface as _, EventDispatcher, EventDispatcherInterface as _,
    Listener,
};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestStack;

/// `new Command($name)`.
fn command(name: &str) -> SharedCommand {
    SharedCommand::new(Command::new(Some(name), None).expect("new Command"))
}

/// `new ConsoleEvent($command, new ArrayInput([]), new NullOutput())`.
fn console_event(command: &SharedCommand) -> ConsoleEvent {
    ConsoleEvent::new(
        Some(command.clone()),
        Input::array(PhpArray::new(), None).expect("new ArrayInput"),
        EventOutput::of(&mut NullOutput::new()),
    )
}

/// `createCommandEvent($command)`.
fn create_command_event(command: &SharedCommand) -> ConsoleCommandEvent {
    ConsoleCommandEvent::new(console_event(command))
}

/// `createTerminateEvent($command)`.
fn create_terminate_event(command: &SharedCommand) -> ConsoleTerminateEvent {
    ConsoleTerminateEvent::new(console_event(command), 0, None)
}

/// `setUp()`, then `new ConsoleLocaleListener('fr', $requestStack)`.
fn set_up(request_stack: RequestStack) -> ConsoleLocaleListener {
    Locale::set_default("de");
    ConsoleLocaleListener::new("fr", request_stack)
}

#[test]
fn testCommandSetsTheDefaultLocale() {
    let listener = set_up(RequestStack::new([]));

    listener.on_command(&create_command_event(&command("app:foo")));

    assert_eq!("fr", Locale::get_default());
}

#[test]
fn testOtherListenersCanSetAnotherLocale() {
    let listener = set_up(RequestStack::new([]));
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_subscriber(Arc::new(listener))
        .expect("addSubscriber");
    dispatcher
        .add_listener(
            "console.command",
            Listener::closure(|_, _, _| {
                Locale::set_default("it");
                Ok(())
            }),
            20,
        )
        .expect("addListener");

    dispatcher
        .dispatch(
            &mut create_command_event(&command("app:foo")),
            Some("console.command"),
        )
        .expect("dispatch");

    assert_eq!("it", Locale::get_default());
}

#[test]
fn testNestedCommandKeepsTheCurrentLocale() {
    let listener = set_up(RequestStack::new([]));
    let outer = command("app:outer");
    let inner = command("app:inner");

    listener.on_command(&create_command_event(&outer));
    Locale::set_default("de");
    listener.on_command(&create_command_event(&inner));

    assert_eq!("de", Locale::get_default());

    listener.on_terminate(&create_terminate_event(&inner));
    listener.on_terminate(&create_terminate_event(&outer));
    listener.on_command(&create_command_event(&inner));

    assert_eq!("fr", Locale::get_default());
}

#[test]
fn testCommandRunDuringARequestKeepsTheCurrentLocale() {
    let request = Request::create_with("/", Create::default()).expect("Request::create");
    let listener = set_up(RequestStack::new([Handle::new(request)]));

    listener.on_command(&create_command_event(&command("app:foo")));

    assert_eq!("de", Locale::get_default());
}
