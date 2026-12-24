//! Port of Symfony\Component\Console\Tests\EventListener\ErrorListenerTest.php.
//!
//! PHPUnit's logger mock records the calls ([`RecordingLogger`]).
//! `NonStringInput` (an input whose string is empty) is an empty
//! `ArrayInput`.
//!
//! Upstream: symfony/console Tests/EventListener/ErrorListenerTest.php
#![expect(
    clippy::unwrap_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console::application::SharedCommand;
use php2rs_rustfony_console::command::command::Command;
use php2rs_rustfony_console::event::console_error_event::ConsoleErrorEvent;
use php2rs_rustfony_console::event::console_event::ConsoleEvent;
use php2rs_rustfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use php2rs_rustfony_console::event::event_output::EventOutput;
use php2rs_rustfony_console::event_listener::ErrorListener;
use php2rs_rustfony_console::exception::ConsoleError;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::output::null_output::NullOutput;
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};

type Call = (LogLevel, String, Context);

/// `$this->createMock(LoggerInterface::class)`, recording its calls.
#[derive(Default)]
struct RecordingLogger {
    calls: Mutex<Vec<Call>>,
}

impl LoggerInterface for RecordingLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.calls
            .lock()
            .unwrap()
            .push((level, message.to_owned(), context));
    }
}

fn listener() -> (ErrorListener, Arc<RecordingLogger>) {
    let logger = Arc::new(RecordingLogger::default());
    let listener = ErrorListener::new(Some(Arc::clone(&logger) as Arc<dyn LoggerInterface>));
    (listener, logger)
}

fn calls(logger: &RecordingLogger) -> Vec<Call> {
    logger.calls.lock().unwrap().clone()
}

fn string(value: &str) -> ContextValue {
    ContextValue::String(value.to_owned())
}

fn event(command: Option<SharedCommand>, input: Input) -> ConsoleEvent {
    ConsoleEvent::new(command, input, EventOutput::of(&mut NullOutput::new()))
}

fn test_run() -> SharedCommand {
    SharedCommand::new(Command::new(Some("test:run"), None).unwrap())
}

#[test]
fn testOnConsoleError() {
    let error = ConsoleError::Thrown(Thrown::new("TypeError", "An error occurred", 0));
    let (listener, logger) = listener();

    let input = Input::argv(&["console.php", "test:run", "--foo=baz", "buzz"], None).unwrap();
    listener.on_console_error(&ConsoleErrorEvent::new(
        event(Some(test_run()), input),
        error.clone(),
    ));

    assert_eq!(
        vec![(
            LogLevel::Critical,
            "Error thrown while running command \"{command}\". Message: \"{message}\"".to_owned(),
            vec![
                (
                    "exception".to_owned(),
                    ContextValue::Exception(Arc::new(error))
                ),
                ("command".to_owned(), string("test:run --foo=baz buzz")),
                ("message".to_owned(), string("An error occurred")),
            ],
        )],
        calls(&logger)
    );
}

#[test]
fn testOnConsoleErrorWithNoCommandAndNoInputString() {
    let error = ConsoleError::Runtime("An error occurred".to_owned());
    let (listener, logger) = listener();

    let input = Input::array(PhpArray::new(), None).unwrap();
    listener.on_console_error(&ConsoleErrorEvent::new(event(None, input), error.clone()));

    assert_eq!(
        vec![(
            LogLevel::Critical,
            "An error occurred while using the console. Message: \"{message}\"".to_owned(),
            vec![
                (
                    "exception".to_owned(),
                    ContextValue::Exception(Arc::new(error))
                ),
                ("message".to_owned(), string("An error occurred")),
            ],
        )],
        calls(&logger)
    );
}

/// `getConsoleTerminateEvent($input, $exitCode)`.
fn get_console_terminate_event(input: Input, exit_code: i64) -> ConsoleTerminateEvent {
    ConsoleTerminateEvent::new(event(Some(test_run()), input), exit_code, None)
}

fn exited(command: &str, code: i64) -> Call {
    (
        LogLevel::Debug,
        "Command \"{command}\" exited with code \"{code}\"".to_owned(),
        vec![
            ("command".to_owned(), string(command)),
            ("code".to_owned(), ContextValue::Value(Value::Int(code))),
        ],
    )
}

#[test]
fn testOnConsoleTerminateForNonZeroExitCodeWritesToLog() {
    let (listener, logger) = listener();

    let input = Input::argv(&["console.php", "test:run"], None).unwrap();
    listener.on_console_terminate(&get_console_terminate_event(input, 255));

    assert_eq!(vec![exited("test:run", 255)], calls(&logger));
}

#[test]
fn testOnConsoleTerminateForZeroExitCodeDoesNotWriteToLog() {
    let (listener, logger) = listener();

    let input = Input::argv(&["console.php", "test:run"], None).unwrap();
    listener.on_console_terminate(&get_console_terminate_event(input, 0));

    assert_eq!(calls(&logger).len(), 0);
}

#[test]
fn testGetSubscribedEvents() {
    assert_eq!(
        [
            ("console.error", "onConsoleError", -128),
            ("console.terminate", "onConsoleTerminate", -128),
        ],
        ErrorListener::get_subscribed_events()
    );
}

#[test]
fn testAllKindsOfInputCanBeLogged() {
    let (listener, logger) = listener();

    listener.on_console_terminate(&get_console_terminate_event(
        Input::argv(&["console.php", "test:run", "--foo=bar"], None).unwrap(),
        255,
    ));
    listener.on_console_terminate(&get_console_terminate_event(
        Input::array(php_array!["name" => "test:run", "--foo" => "bar"], None).unwrap(),
        255,
    ));
    listener.on_console_terminate(&get_console_terminate_event(
        Input::string("test:run --foo=bar").unwrap(),
        255,
    ));

    assert_eq!(vec![exited("test:run --foo=bar", 255); 3], calls(&logger));
}
