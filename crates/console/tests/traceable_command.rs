//! Port of Symfony\Component\Console\Tests\Command\TraceableCommandTest.php.
//!
//! `LoopExampleCommand` overrides `run()` (`AbstractLoopCommand`) through
//! [`CommandHandler::run`]; its `SymfonyStyle` reads a copy of the input,
//! so that `parent::run()` can bind the input itself.
//!
//! Upstream: symfony/console Tests/Command/TraceableCommandTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::sync::Arc;
use std::time::Duration;

use php2rs_compatibility_tools::value::ops::to_float;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console::application::Application;
use php2rs_rustfony_console::attribute::as_command::AsCommand;
use php2rs_rustfony_console::command::command::{Code, Command, CommandHandler, FAILURE, SUCCESS};
use php2rs_rustfony_console::command::invokable_command::Function;
use php2rs_rustfony_console::command::signalable_command_interface::SignalableCommandInterface;
use php2rs_rustfony_console::command::traceable_command::TraceableCommand;
use php2rs_rustfony_console::exception::Result;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::output::null_output::NullOutput;
use php2rs_rustfony_console::output::output::OutputInterface;
use php2rs_rustfony_console::style::symfony_style::SymfonyStyle;
use php2rs_rustfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use rstest::{fixture, rstest};
use symfony_stopwatch::Stopwatch;

use super::invokable_fixtures::{ask_command, invokable_test_command};

fn command(function: Function) -> Command {
    Command::new(None, Some(Code::from(function))).expect("command")
}

/// `LoopExampleCommand` (Tests/Fixtures/LoopExampleCommand.php), with
/// `AbstractLoopCommand::run()`.
struct LoopExampleCommand;

impl LoopExampleCommand {
    /// `AbstractLoopCommand::run()`.
    fn run_loop(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let style_input = input.clone();
        let mut io = SymfonyStyle::new(&style_input, output)?;
        let contexts = [1, 2, 3];
        io.progress_start(3, None)?;
        let mut code = SUCCESS;

        for _ignored in contexts {
            io.progress_advance(1)?;
            if command.parent_run(self, input, io.output()).is_err() {
                code = FAILURE;
            }
        }
        io.progress_finish()?;
        io.output().writeln("\nLoop finished.")?;

        Ok(code)
    }
}

impl CommandHandler for LoopExampleCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\Fixtures\\LoopExampleCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::new("app:loop:example"))
    }

    fn run(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Option<Result<i64>> {
        Some(self.run_loop(command, input, output))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        output.writeln(" Hello world")?;
        Ok(SUCCESS)
    }
}

fn loop_example_command() -> Command {
    Command::with_handler(LoopExampleCommand, None).expect("LoopExampleCommand")
}

/// `setUp()`: an application with `LoopExampleCommand` and
/// `InvokableTestCommand`.
#[fixture]
fn application() -> Application {
    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application
        .add_command(loop_example_command())
        .expect("addCommand");
    application
        .add_command(command(invokable_test_command()))
        .expect("addCommand");
    application
}

/// `assertLoopOutputCorrectness($output)` (`DIRECTORY_SEPARATOR` is '/').
fn assert_loop_output_correctness(output: &str) {
    let complete_char = '▓';
    let pattern =
        fancy_regex::Regex::new(&format!("3/3\\s+\\[{complete_char}+]\\s+100%")).expect("regex");
    assert!(pattern.is_match(output).expect("match"), "{output}");
    assert!(output.contains("Loop finished."), "{output}");
    assert_eq!(3, output.matches("Hello world").count(), "{output}");
}

#[rstest]
fn testRunIsOverriddenWithoutProfile(mut application: Application) {
    let command = application.find("app:loop:example").expect("find");
    let mut tester = CommandTester::new(command);
    let status = tester.execute(PhpArray::new(), ExecuteOptions::default());
    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));

    let output = tester.get_display(false).expect("display");
    assert_loop_output_correctness(&output);
}

#[rstest]
fn testRunIsNotOverriddenWithProfile(mut application: Application) {
    // Simulate the bug environment by wrapping
    // our command in TraceableCommand, which is what Symfony does
    // when you use the --profile option.
    let command = loop_example_command();
    let traceable = TraceableCommand::new(&command.into(), Arc::new(Stopwatch::new(false)))
        .expect("TraceableCommand");

    application
        .add_command(traceable.shared().clone())
        .expect("addCommand");

    let mut tester = CommandTester::new(traceable.shared().clone());
    let status = tester.execute(PhpArray::new(), ExecuteOptions::default());
    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));

    let output = tester.get_display(false).expect("display");
    assert_loop_output_correctness(&output);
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
        arguments.get(&php2rs_compatibility_tools::value::Key::from("name"))
    );
    assert!(trace.is_interactive);
    assert_eq!(php_array!["name" => "Robin"], trace.interactive_inputs);
}

/// The command of `testDurationsDontContainThePreviousCalls()`.
struct SleepingCommand;

impl SignalableCommandInterface for SleepingCommand {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>> {
        Ok(vec![2, 15])
    }

    fn handle_signal(&self, _signal: i64, _previous_exit_code: Option<i64>) -> Result<Option<i64>> {
        std::thread::sleep(Duration::from_millis(2));
        Ok(None)
    }
}

impl CommandHandler for SleepingCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Command\\Command@anonymous"
    }

    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        Some(Arc::new(Self))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        std::thread::sleep(Duration::from_millis(2));
        Ok(SUCCESS)
    }
}

#[test]
fn testDurationsDontContainThePreviousCalls() {
    let command = Command::with_handler(SleepingCommand, Some("foo")).expect("command");
    let stopwatch = Arc::new(Stopwatch::default());
    let traceable =
        TraceableCommand::new(&command.into(), Arc::clone(&stopwatch)).expect("traceable");

    let signalable = traceable.shared().lock().signalable().expect("signalable");
    for signal in [2, 15, 2] {
        signalable.handle_signal(signal, Some(0)).expect("signal");
    }

    let durations: f64 = traceable
        .trace()
        .handled_signals
        .values()
        .filter_map(Value::as_array)
        .filter_map(|handled| handled.get(&"duration".into()))
        .map(to_float)
        .sum();
    let event = stopwatch.get_event("foo.handle_signal").expect("event");
    assert!((event.get_duration().as_f64() - durations).abs() < 0.001);

    for _ in 0..2 {
        let mut input = Input::array(PhpArray::new(), None).expect("input");
        traceable
            .shared()
            .lock()
            .run(&mut input, &mut NullOutput::new())
            .expect("run");
    }

    let periods = stopwatch.get_event("foo").expect("event").get_periods();
    assert_eq!(
        format!("{} ms", periods[1].get_duration().as_f64()),
        traceable.trace().duration
    );
}
