//! Port of Symfony\Component\Console\Tests\Command\TraceableCommandTest.php.
//!
//! The two tests on `LoopExampleCommand` stay pending: its
//! `AbstractLoopCommand::run()` draws a progress bar (`SymfonyStyle`'s
//! `progressStart()`), and progress bars are not ported.
//!
//! Upstream: symfony/console Tests/Command/TraceableCommandTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_console::application::Application;
use symfony_console::command::command::{Code, Command};
use symfony_console::command::invokable_command::Function;
use symfony_console::command::traceable_command::TraceableCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_stopwatch::Stopwatch;

use super::invokable_fixtures::{ask_command, invokable_test_command};

fn command(function: Function) -> Command {
    Command::new(None, Some(Code::from(function))).expect("command")
}

/// `setUp()`: an application with `InvokableTestCommand`
/// (`LoopExampleCommand` is not ported).
#[fixture]
fn application() -> Application {
    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application
        .add_command(command(invokable_test_command()))
        .expect("addCommand");
    application
}

fn traceable(application: &mut Application, name: &str) -> TraceableCommand {
    let command = application.find(name).expect("find");
    TraceableCommand::new(&command, Arc::new(Stopwatch::new(false))).expect("TraceableCommand")
}

#[rstest]
fn testRunOnInvokableCommand(mut application: Application) {
    let traceable = traceable(&mut application, "invokable:test");

    let mut tester = CommandTester::new(traceable.shared().clone());
    let status = tester.execute(PhpArray::new(), ExecuteOptions::default());

    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));
}

/// `execute([], ['interactive' => true])` of the traced
/// `InvokableWithAskCommand` with `$answer`; the display.
fn run_ask(application: &mut Application, answer: &str) -> (TraceableCommand, String) {
    application
        .add_command(command(ask_command()))
        .expect("addCommand");
    let traceable = traceable(application, "invokable:ask");

    let mut tester = CommandTester::new(traceable.shared().clone());
    tester.set_inputs([answer]);
    let status = tester.execute(
        PhpArray::new(),
        ExecuteOptions {
            interactive: Some(true),
            ..ExecuteOptions::default()
        },
    );
    assert_eq!(0, status.expect("status"));
    let display = tester.get_display(false).expect("display");
    (traceable, display)
}

#[rstest]
fn testRunOnInvokableCommandWithAskAttribute(mut application: Application) {
    let (_, display) = run_ask(&mut application, "World");

    assert!(display.contains("What is your name?"), "{display}");
    assert!(display.contains("Hello World"), "{display}");
}

#[rstest]
fn testArgumentsCaptureValueSetDuringInteract(mut application: Application) {
    let (traceable, _) = run_ask(&mut application, "Robin");
    let trace = traceable.trace();

    let arguments = trace.arguments.clone().expect("arguments");
    assert_eq!(
        Some(&Value::from("Robin")),
        arguments.get(&php_value::Key::from("name"))
    );
    assert!(trace.is_interactive);
    assert_eq!(php_array!["name" => "Robin"], trace.interactive_inputs);
}
