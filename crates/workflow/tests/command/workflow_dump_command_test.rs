//! Port of Tests/Command/WorkflowDumpCommandTest.php.
//!
//! Upstream: symfony/workflow Tests/Command/WorkflowDumpCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_workflow::command::{WorkflowDumpCommand, Workflows};
use php2rs_rustfony_workflow::{
    Definition, InitialPlaces, Transition, Workflow, WorkflowInterface,
};
use rstest::rstest;
use symfony_console::ConsoleError;
use symfony_console::application::Application;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};

/// `new Definition(['a', 'b'], [new Transition('t1', 'a', 'b')])`.
fn definition() -> Arc<Definition> {
    let transition = Arc::new(Transition::new("t1", ["a"], ["b"]).unwrap());
    Arc::new(Definition::new(["a", "b"], [transition], InitialPlaces::None, None).unwrap())
}

/// `new ServiceLocator(['wf' => static fn () => $workflow])`.
fn locator(workflow: Arc<dyn WorkflowInterface>) -> Workflows {
    vec![("wf".to_owned(), Arc::new(move || workflow.clone()))]
}

/// `['name' => 'wf', ...$options]`.
fn input(with_listeners: bool) -> PhpArray {
    let mut input = PhpArray::new();
    input.insert("name", Value::from("wf"));
    if with_listeners {
        input.insert("--with-listeners", Value::Bool(true));
    }
    input
}

/// `provideCompletionSuggestions()`.
#[rstest]
#[case::option_dump_format(&["--dump-format", ""], &["puml", "mermaid", "dot"])]
fn testComplete(#[case] input: &[&str], #[case] expected_suggestions: &[&str]) {
    let mut application = Application::default();
    application
        .add_command(WorkflowDumpCommand::command(Vec::new(), None).unwrap())
        .unwrap();

    let tester = CommandCompletionTester::new(application.find("workflow:dump").unwrap());
    let suggestions = tester.complete(input).unwrap();
    assert_eq!(expected_suggestions, suggestions.as_slice());
}

#[test]
fn testWithListenersFoldsListenersIntoTransitionMetadata() {
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_listener(
            "workflow.wf.transition.t1",
            Listener::closure(|_, _, _| Ok(())),
            0,
        )
        .unwrap();

    let workflow = Workflow::new(
        definition(),
        None,
        Some(dispatcher.clone() as Arc<dyn EventDispatcherInterface>),
        "wf",
        None,
    )
    .unwrap();

    let command = WorkflowDumpCommand::command(locator(workflow), Some(dispatcher)).unwrap();
    let mut tester = CommandTester::new(command);
    tester
        .execute(input(true), ExecuteOptions::default())
        .unwrap();

    let output = tester.get_display(false).unwrap();
    assert!(output.contains("Listener #0"), "{output}");
}

#[test]
fn testWithListenersWithoutDispatcherThrows() {
    let workflow = Workflow::new(definition(), None, None, "wf", None).unwrap();

    let command = WorkflowDumpCommand::command(locator(workflow), None).unwrap();
    let mut tester = CommandTester::new(command);

    let error = tester
        .execute(input(true), ExecuteOptions::default())
        .expect_err("an InvalidArgumentException");
    assert_eq!(
        ConsoleError::InvalidArgument(
            "You cannot use the \"--with-listeners\" option if a dispatcher is not injected in the constructor.".to_owned()
        ),
        error
    );
}

#[test]
fn testWithListenersWithoutFlagDoesNotInvokeExtractor() {
    let workflow = Workflow::new(definition(), None, None, "wf", None).unwrap();

    // No dispatcher injected; without --with-listeners the command still runs.
    let command = WorkflowDumpCommand::command(locator(workflow), None).unwrap();
    let mut tester = CommandTester::new(command);
    let status = tester
        .execute(input(false), ExecuteOptions::default())
        .unwrap();

    assert_eq!(
        (0, false),
        (
            status,
            tester.get_display(false).unwrap().contains("Listener #")
        )
    );
}
