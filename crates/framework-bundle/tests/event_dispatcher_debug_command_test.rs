//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\EventDispatcherDebugCommandTest.php.
//! The listeners are the function `var_dump`.
//!
//! Upstream: symfony/framework-bundle Tests/Command/EventDispatcherDebugCommandTest.php

use std::sync::Arc;

use rstest::rstest;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_event_dispatcher::dependency_injection::EventDispatcherObject;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_framework_bundle::command::event_dispatcher_debug_command::EventDispatcherDebugCommand;

/// `MessageEvent::class`.
const MESSAGE_EVENT: &str = "Symfony\\Component\\Mailer\\Event\\MessageEvent";

/// `new EventDispatcher()` with a `var_dump` listener for each event.
fn dispatcher(events: &[&str]) -> EventDispatcherObject {
    let dispatcher = EventDispatcher::new();
    for event in events {
        dispatcher
            .add_listener(event, Listener::function("var_dump", |_, _, _| Ok(())), 0)
            .unwrap();
    }
    EventDispatcherObject::full(
        "Symfony\\Component\\EventDispatcher\\EventDispatcher",
        Arc::new(dispatcher) as Arc<dyn EventDispatcherInterface>,
    )
}

/// `createCommandCompletionTester()`.
fn create_command_completion_tester() -> CommandCompletionTester {
    let dispatchers = ServiceLocator::new(vec![
        (
            "event_dispatcher".to_owned(),
            LocatorEntry::new(|_: &ServiceLocator| {
                Ok(dispatcher(&[MESSAGE_EVENT, "console.command"]).into_value())
            }),
        ),
        (
            "other_event_dispatcher".to_owned(),
            LocatorEntry::new(|_: &ServiceLocator| {
                Ok(dispatcher(&["other_event", "App\\OtherEvent"]).into_value())
            }),
        ),
    ]);
    let command = EventDispatcherDebugCommand::command(Arc::new(dispatchers)).unwrap();

    CommandCompletionTester::new(command)
}

#[rstest]
#[case::event(&[""], &[MESSAGE_EVENT, "console.command"])]
#[case::event_for_other_dispatcher(&["--dispatcher", "other_event_dispatcher", ""], &["other_event", "App\\OtherEvent"])]
#[case::dispatcher(&["--dispatcher="], &["event_dispatcher", "other_event_dispatcher"])]
#[case::format(&["--format="], &["txt", "xml", "json", "md"])]
fn testComplete(#[case] input: &[&str], #[case] expected_suggestions: &[&str]) {
    let tester = create_command_completion_tester();

    let suggestions = tester.complete(input).unwrap();

    assert_eq!(expected_suggestions, suggestions.as_slice());
}
