//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\EventDispatcherDebugCommandTest.php.
//! The listeners are the function `var_dump`.
//!
//! Upstream: symfony/framework-bundle Tests/Command/EventDispatcherDebugCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_framework_bundle::command::event_dispatcher_debug_command::EventDispatcherDebugCommand;
use php2rs_rustfony_framework_bundle::run_time_classes;
use rstest::rstest;
use symfony_console::application::SharedCommand;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_event_dispatcher::dependency_injection::EventDispatcherObject;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};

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

#[test]
fn testDispatchersOption() {
    let dispatchers = ServiceLocator::new(
        ["event_dispatcher", "other_event_dispatcher"]
            .map(|id| {
                (
                    id.to_owned(),
                    LocatorEntry::new(|_: &ServiceLocator| Ok(dispatcher(&[]).into_value())),
                )
            })
            .into(),
    );
    let command = EventDispatcherDebugCommand::command(Arc::new(dispatchers)).unwrap();
    let mut tester = CommandTester::new(command);
    tester
        .execute(
            php_array!["--dispatchers" => true],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    let output = tester.get_display(false).unwrap();
    assert!(output.contains("event_dispatcher"));
    assert!(output.contains("other_event_dispatcher"));
}

/// The commands that the container makes, and the names they have.
#[rstest]
#[case::event_dispatcher(
    "Symfony\\Bundle\\FrameworkBundle\\Command\\EventDispatcherDebugCommand",
    "debug:event-dispatcher",
    true
)]
#[case::router_match(
    "Symfony\\Component\\Routing\\Command\\RouterMatchCommand",
    "router:match",
    true
)]
#[case::yaml_lint(
    "Symfony\\Bundle\\FrameworkBundle\\Command\\YamlLintCommand",
    "lint:yaml",
    false
)]
#[case::xliff_lint(
    "Symfony\\Bundle\\FrameworkBundle\\Command\\XliffLintCommand",
    "lint:xliff",
    true
)]
fn the_container_makes_the_command(
    #[case] class: &str,
    #[case] name: &str,
    #[case] with_locator: bool,
) {
    let arguments = if with_locator {
        PhpArray::list([ServiceLocator::new(Vec::new()).into_value()])
    } else {
        PhpArray::new()
    };
    let service = run_time_classes()
        .class(class)
        .unwrap()
        .constructor
        .as_ref()
        .unwrap()
        .call(&arguments)
        .unwrap();

    let command = SharedCommand::from_value(&service).unwrap();

    assert_eq!(Some(name), command.lock().get_name());
}
