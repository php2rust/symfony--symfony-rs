//! Port of Symfony\Bridge\Monolog\Tests\Handler\ConsoleHandlerTest.php
//!
//! The mocked `OutputInterface` is [`MockOutput`]: `getVerbosity()` gives
//! the next value of a list (the last one again when the list is used up)
//! and counts its calls, and `write()` keeps its messages. The `Output`
//! mock with its `doWrite()` mocked is an `Output` over a [`DoWrites`]
//! sink that keeps each call. The events share their output
//! ([`EventOutput::shared`]), as the PHP events hold the output object.
//! The stubbed `InputInterface` is an `ArrayInput` set (non-)interactive.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Handler/ConsoleHandlerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use monolog::handler::{FormattableHandlerInterface, HandlerInterface, TestHandler};
use monolog::{Level, LogRecord, Logger, SharedHandler};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, php_array};
use php2rs_rustfony_monolog_bridge::formatter::console_formatter;
use php2rs_rustfony_monolog_bridge::handler::{ConsoleHandler, ConsoleHandlerOptions};
use rstest::rstest;
use symfony_console::application::SharedCommand;
use symfony_console::command::command::{Command, SUCCESS};
use symfony_console::event::console_command_event::ConsoleCommandEvent;
use symfony_console::event::console_event::ConsoleEvent;
use symfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use symfony_console::event::event_output::EventOutput;
use symfony_console::exception::Result as ConsoleResult;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::input::input::Input;
use symfony_console::output::output::{
    BufferedOutput, Output, OutputInterface, Sink, VERBOSITY_DEBUG, VERBOSITY_NORMAL,
    VERBOSITY_QUIET, VERBOSITY_SILENT, VERBOSITY_VERBOSE, VERBOSITY_VERY_VERBOSE,
};
use symfony_console::output::shared_output::SharedOutputRef;
use symfony_console::{console_events, env};
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface, EventDispatcher, EventDispatcherInterface, EventSubscriber,
    Listener,
};

use crate::record_factory::{RecordFactory, create};

/// `$this->createMock(OutputInterface::class)`.
#[derive(Debug, Default)]
struct MockOutput {
    /// What `getVerbosity()` gives, in order; the last value repeats.
    verbosities: Vec<i64>,
    /// How many times `getVerbosity()` was called.
    verbosity_calls: Mutex<usize>,
    /// The messages of each `write()` call.
    writes: Vec<String>,
    formatter: OutputFormatter,
}

impl MockOutput {
    fn returning(verbosities: &[i64]) -> Self {
        Self {
            verbosities: verbosities.to_vec(),
            ..Self::default()
        }
    }

    fn verbosity_calls(&self) -> usize {
        *self
            .verbosity_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl OutputInterface for MockOutput {
    fn write_messages(&mut self, messages: &[&str], _: bool, _: i64) -> ConsoleResult<()> {
        self.writes.extend(messages.iter().map(|&m| m.to_owned()));
        Ok(())
    }

    fn set_verbosity(&mut self, _: i64) {}

    fn get_verbosity(&self) -> i64 {
        let mut calls = self
            .verbosity_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let value = self
            .verbosities
            .get(*calls)
            .or_else(|| self.verbosities.last())
            .copied()
            .unwrap_or(0);
        *calls += 1;
        value
    }

    fn set_decorated(&mut self, _: bool) {}

    fn is_decorated(&self) -> bool {
        false
    }

    fn set_formatter(&mut self, formatter: OutputFormatter) {
        self.formatter = formatter;
    }

    fn get_formatter(&mut self) -> &mut OutputFormatter {
        &mut self.formatter
    }
}

/// The mocked `doWrite($message, $newline)`: each call's arguments.
#[derive(Debug, Default)]
struct DoWrites(Vec<(String, bool)>);

impl Sink for DoWrites {
    fn do_write(&mut self, message: &str, newline: bool) {
        self.0.push((message.to_owned(), newline));
    }
}

/// An output and the handle the handler takes of it.
fn shared<T: OutputInterface + Send + 'static>(output: T) -> (Arc<Mutex<T>>, SharedOutputRef) {
    let output = Arc::new(Mutex::new(output));
    let shared: SharedOutputRef = Arc::clone(&output) as SharedOutputRef;
    (output, shared)
}

/// `new ConsoleHandler($output, $bubble, $verbosityLevelMap)`.
fn handler(output: Option<SharedOutputRef>, bubble: bool, map: &[(i64, Level)]) -> ConsoleHandler {
    ConsoleHandler::new(ConsoleHandlerOptions {
        output,
        bubble: Some(bubble),
        verbosity_level_map: map.to_vec(),
        ..ConsoleHandlerOptions::default()
    })
}

/// `RecordFactory::create($level)`.
fn record(level: Level) -> LogRecord {
    RecordFactory {
        level,
        ..RecordFactory::default()
    }
    .create()
}

/// `RecordFactory::create($level, 'My info message', 'app', datetime: new
/// \DateTimeImmutable('2013-05-29 16:21:54'))`.
fn info_record(level: Level) -> LogRecord {
    RecordFactory {
        level,
        message: "My info message".to_owned(),
        channel: "app".to_owned(),
        datetime: Some("2013-05-29 16:21:54"),
        ..RecordFactory::default()
    }
    .create()
}

/// `"16:21:54 $levelName [app] My info message\n"`, the level name padded
/// to 9 characters.
fn expected_log(level: Level) -> String {
    format!("16:21:54 {:<9} [app] My info message\n", level.get_name())
}

/// An input that is interactive or not.
fn input(interactive: bool) -> Input {
    let input = Input::array(PhpArray::new(), None).unwrap();
    input.set_interactive(interactive);
    input
}

/// `new Command($name)`.
fn command(name: &str) -> SharedCommand {
    SharedCommand::new(Command::new(Some(name), None).unwrap())
}

/// `new ConsoleCommandEvent(new Command($name), new ArrayInput([]), $output)`.
fn command_event(name: &str, output: &SharedOutputRef) -> ConsoleCommandEvent {
    ConsoleCommandEvent::new(ConsoleEvent::new(
        Some(command(name)),
        input(true),
        EventOutput::shared(Arc::clone(output)),
    ))
}

/// `new ConsoleTerminateEvent(new Command($name), new ArrayInput([]),
/// $output, $exitCode)`.
fn terminate_event(name: &str, output: &SharedOutputRef, exit_code: i64) -> ConsoleTerminateEvent {
    ConsoleTerminateEvent::new(
        ConsoleEvent::new(
            Some(command(name)),
            input(true),
            EventOutput::shared(Arc::clone(output)),
        ),
        exit_code,
        None,
    )
}

/// `new BufferedOutput()` at debug verbosity.
fn debug_buffered_output() -> (Arc<Mutex<BufferedOutput>>, SharedOutputRef) {
    shared(BufferedOutput::new(Some(VERBOSITY_DEBUG), false, None))
}

/// `$output->fetch()`.
fn fetch(output: &Mutex<BufferedOutput>) -> String {
    output.lock().unwrap().fetch()
}

/// A listener that logs `message` at the info level.
fn log_listener(logger: &Arc<Logger>, message: &'static str) -> Listener {
    let logger = Arc::clone(logger);
    Listener::closure(move |_, _, _| {
        logger
            .add_record(Level::Info, message, PhpArray::new(), None)
            .unwrap();
        Ok(())
    })
}

#[test]
fn testConstructor() {
    let handler = handler(None, false, &[]);

    assert!(
        !handler.get_bubble(),
        "the bubble parameter gets propagated"
    );
}

#[test]
fn testIsHandling() {
    let handler = ConsoleHandler::default();

    assert!(
        !handler.is_handling(&create()),
        "->isHandling returns false when no output is set"
    );
}

#[rstest]
#[case::quiet_error(VERBOSITY_QUIET, Level::Error, true, &[])]
#[case::quiet_warning(VERBOSITY_QUIET, Level::Warning, false, &[])]
#[case::normal_warning(VERBOSITY_NORMAL, Level::Warning, true, &[])]
#[case::normal_notice(VERBOSITY_NORMAL, Level::Notice, false, &[])]
#[case::verbose_notice(VERBOSITY_VERBOSE, Level::Notice, true, &[])]
#[case::verbose_info(VERBOSITY_VERBOSE, Level::Info, false, &[])]
#[case::very_verbose_info(VERBOSITY_VERY_VERBOSE, Level::Info, true, &[])]
#[case::very_verbose_debug(VERBOSITY_VERY_VERBOSE, Level::Debug, false, &[])]
#[case::debug_debug(VERBOSITY_DEBUG, Level::Debug, true, &[])]
#[case::debug_emergency(VERBOSITY_DEBUG, Level::Emergency, true, &[])]
#[case::custom_map_normal_notice(
    VERBOSITY_NORMAL,
    Level::Notice,
    true,
    &[(VERBOSITY_NORMAL, Level::Notice)]
)]
#[case::custom_map_debug_notice(
    VERBOSITY_DEBUG,
    Level::Notice,
    true,
    &[(VERBOSITY_NORMAL, Level::Notice)]
)]
fn testVerbosityMapping(
    #[case] verbosity: i64,
    #[case] level: Level,
    #[case] is_handling: bool,
    #[case] map: &[(i64, Level)],
) {
    let (mock, output) = shared(MockOutput::returning(&[verbosity]));
    let handler = handler(Some(output), true, map);
    let handled = handler.is_handling(&record(level));
    let verbosity_calls = mock.lock().unwrap().verbosity_calls();

    // check that the handler actually outputs the record if it handles it
    let (real, real_output) = shared(Output::with_sink(
        DoWrites::default(),
        Some(verbosity),
        false,
        None,
    ));
    let handler = self::handler(Some(real_output), true, map);
    let stopped = handler.handle(info_record(level)).unwrap();
    let writes = std::mem::take(&mut real.lock().unwrap().sink_mut().0);
    let expected = if is_handling {
        vec![(expected_log(level), false)]
    } else {
        Vec::new()
    };

    assert_eq!(
        (is_handling, true, expected, false),
        (handled, verbosity_calls >= 1, writes, stopped),
        "->isHandling returns correct value depending on console verbosity and log level; \
         the handler finished handling the log"
    );
}

#[rstest]
#[case::silent_warning(VERBOSITY_SILENT, Level::Warning, false, false, &[])]
#[case::normal_warning(VERBOSITY_NORMAL, Level::Warning, true, true, &[])]
#[case::normal_info(VERBOSITY_NORMAL, Level::Info, false, false, &[])]
#[case::silent_mapped_warning(
    VERBOSITY_SILENT,
    Level::Warning,
    true,
    false,
    &[(VERBOSITY_SILENT, Level::Warning)]
)]
#[case::silent_mapped_error(
    VERBOSITY_SILENT,
    Level::Warning,
    false,
    false,
    &[(VERBOSITY_SILENT, Level::Error)]
)]
#[case::silent_emergency(VERBOSITY_SILENT, Level::Emergency, false, false, &[])]
#[case::silent_mapped_emergency(
    VERBOSITY_SILENT,
    Level::Emergency,
    true,
    false,
    &[(VERBOSITY_SILENT, Level::Emergency)]
)]
fn testHandleOrBubbleSilent(
    #[case] verbosity: i64,
    #[case] level: Level,
    #[case] is_handling: bool,
    #[case] is_writing: bool,
    #[case] map: &[(i64, Level)],
) {
    let (mock, output) = shared(MockOutput::returning(&[verbosity]));
    let handler = handler(Some(output), false, map);
    let handled = handler.is_handling(&record(level));
    let verbosity_calls = mock.lock().unwrap().verbosity_calls();

    // check that the handler actually outputs the record if it handles it at verbosity above SILENT
    let (real, real_output) = shared(Output::with_sink(
        DoWrites::default(),
        Some(verbosity),
        false,
        None,
    ));
    let handler = self::handler(Some(real_output), false, map);
    let stopped = handler.handle(info_record(level)).unwrap();
    let writes = std::mem::take(&mut real.lock().unwrap().sink_mut().0);
    let expected = if is_writing {
        vec![(expected_log(level), false)]
    } else {
        Vec::new()
    };

    assert_eq!(
        (is_handling, true, expected, is_handling),
        (handled, verbosity_calls >= 1, writes, stopped),
        "->isHandling returns correct value depending on console verbosity and log level; \
         the handler bubbled correctly when it did not output the message"
    );
}

#[test]
fn testVerbosityChanged() {
    let (mock, output) = shared(MockOutput::returning(&[VERBOSITY_QUIET, VERBOSITY_DEBUG]));
    let handler = ConsoleHandler::new(ConsoleHandlerOptions {
        output: Some(output),
        ..ConsoleHandlerOptions::default()
    });

    let quiet = handler.is_handling(&record(Level::Notice));
    let debug = handler.is_handling(&record(Level::Notice));

    assert_eq!(
        (false, true, 2),
        (quiet, debug, mock.lock().unwrap().verbosity_calls()),
        "when verbosity is set to quiet, the handler does not handle the log; \
         since the verbosity of the output increased externally, the handler is now handling the log"
    );
}

#[test]
fn testGetFormatter() {
    let handler = ConsoleHandler::default();
    let formatter = handler.get_formatter().unwrap();

    assert!(
        formatter
            .as_any()
            .is_some_and(<dyn std::any::Any>::is::<console_formatter::ConsoleFormatter>),
        "->getFormatter returns ConsoleFormatter by default"
    );
}

#[test]
fn testWritingAndFormatting() {
    let (mock, output) = shared(MockOutput::returning(&[VERBOSITY_DEBUG]));
    let handler = handler(None, false, &[]);
    handler.set_output(output);

    let stopped = handler.handle(info_record(Level::Info)).unwrap();

    assert_eq!(
        (
            vec!["16:21:54 <fg=green>INFO     </> <comment>[app]</> My info message\n".to_owned()],
            true
        ),
        (std::mem::take(&mut mock.lock().unwrap().writes), stopped),
        "The handler finished handling the log as bubble is false."
    );
}

#[test]
fn testLogsFromListeners() {
    let (output, shared_output) = debug_buffered_output();
    let handler = Arc::new(handler(None, false, &[]));
    let logger = Arc::new(Logger::new("app"));
    logger.push_handler(Arc::clone(&handler) as SharedHandler);

    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_listener(
            console_events::COMMAND,
            log_listener(&logger, "Before command message."),
            0,
        )
        .unwrap();
    dispatcher
        .add_listener(
            console_events::TERMINATE,
            log_listener(&logger, "Before terminate message."),
            0,
        )
        .unwrap();
    dispatcher
        .add_subscriber(Arc::clone(&handler) as Arc<dyn EventSubscriber>)
        .unwrap();
    dispatcher
        .add_listener(
            console_events::COMMAND,
            log_listener(&logger, "After command message."),
            0,
        )
        .unwrap();
    dispatcher
        .add_listener(
            console_events::TERMINATE,
            log_listener(&logger, "After terminate message."),
            0,
        )
        .unwrap();

    let mut event = command_event("foo", &shared_output);
    dispatcher
        .dispatch(&mut event, Some(console_events::COMMAND))
        .unwrap();
    let command_out = fetch(&output);

    let mut event = terminate_event("foo", &shared_output, 0);
    dispatcher
        .dispatch(&mut event, Some(console_events::TERMINATE))
        .unwrap();
    let terminate_out = fetch(&output);

    assert_eq!(
        (true, true, true, true),
        (
            command_out.contains("Before command message."),
            command_out.contains("After command message."),
            terminate_out.contains("Before terminate message."),
            terminate_out.contains("After terminate message."),
        ),
        "command output: {command_out:?}; terminate output: {terminate_out:?}"
    );
}

#[rstest]
#[case::interactive(true, (true, false))]
#[case::not_interactive(false, (false, true))]
fn testInteractiveOnly(#[case] interactive: bool, #[case] expected: (bool, bool)) {
    let (_, output) = shared(MockOutput::default());
    let message = RecordFactory {
        level: Level::Info,
        message: "My info message".to_owned(),
        ..RecordFactory::default()
    }
    .create();
    let handler = ConsoleHandler::new(ConsoleHandlerOptions {
        interactive_only: true,
        ..ConsoleHandlerOptions::default()
    });
    handler.set_input(&input(interactive));
    handler.set_output(output);

    assert_eq!(
        expected,
        (handler.is_handling(&message), handler.get_bubble()),
        "->isHandling and ->getBubble follow whether the input is interactive"
    );
}

/// `testInteractiveOnlyPreventsPropagationWhenInteractive` and
/// `testInteractiveOnlyAllowsPropagationWhenNotInteractive`: whether the
/// sibling handler gets the record.
#[rstest]
#[case::testInteractiveOnlyPreventsPropagationWhenInteractive(true, false)]
#[case::testInteractiveOnlyAllowsPropagationWhenNotInteractive(false, true)]
fn interactive_only_propagation(#[case] interactive: bool, #[case] sibling_gets_records: bool) {
    let console_handler = Arc::new(ConsoleHandler::new(ConsoleHandlerOptions {
        bubble: Some(true),
        interactive_only: true,
        ..ConsoleHandlerOptions::default()
    }));
    console_handler.set_input(&input(interactive));
    let (_, output) = shared(BufferedOutput::new(Some(VERBOSITY_VERBOSE), false, None));
    console_handler.set_output(output);

    let sibling = Arc::new(TestHandler::new(Level::Debug, true).unwrap());
    let logger = Logger::with(
        "test",
        vec![
            console_handler as SharedHandler,
            Arc::clone(&sibling) as SharedHandler,
        ],
        Vec::new(),
        None,
        None,
    );

    logger
        .add_record(Level::Warning, "hello", php_array![], None)
        .unwrap();

    assert_eq!(
        sibling_gets_records,
        sibling.has_records(Level::Warning).unwrap(),
        "the sibling handler gets the records unless interactive_only is true and the input is interactive"
    );
}

#[test]
fn testNestedCommandsDoNotCloseHandler() {
    let (output, shared_output) = debug_buffered_output();
    let handler = Arc::new(handler(None, false, &[]));
    let logger = Logger::new("app");
    logger.push_handler(Arc::clone(&handler) as SharedHandler);

    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_subscriber(Arc::clone(&handler) as Arc<dyn EventSubscriber>)
        .unwrap();

    let log = |message: &str| {
        logger
            .add_record(Level::Info, message, PhpArray::new(), None)
            .unwrap();
    };

    dispatcher
        .dispatch(
            &mut command_event("messenger:consume", &shared_output),
            Some(console_events::COMMAND),
        )
        .unwrap();
    log("log from parent");
    let parent_out = fetch(&output);

    let (_, sub_output) = shared(BufferedOutput::new(None, false, None));
    dispatcher
        .dispatch(
            &mut command_event("nested:task", &sub_output),
            Some(console_events::COMMAND),
        )
        .unwrap();
    dispatcher
        .dispatch(
            &mut terminate_event("nested:task", &sub_output, SUCCESS),
            Some(console_events::TERMINATE),
        )
        .unwrap();

    log("log after sub-command");
    let after_sub_out = fetch(&output);

    // Parent command terminates: handler must be closed now
    dispatcher
        .dispatch(
            &mut terminate_event("messenger:consume", &shared_output, SUCCESS),
            Some(console_events::TERMINATE),
        )
        .unwrap();

    assert_eq!(
        (true, true, false),
        (
            parent_out.contains("log from parent"),
            after_sub_out.contains("log after sub-command"),
            handler.is_handling(&record(Level::Debug)),
        ),
        "Handler must still be active after nested command terminates, and closed after main command terminates"
    );
}

/// `createHandler($channels, $output, $bubble)`: a command ran with the
/// channels in `$_ENV['SYMFONY_CONSOLE_LOG_CHANNELS']`.
fn create_handler(channels: &[&str], bubble: bool) -> Result<ConsoleHandler, Thrown> {
    let (_, output) = debug_buffered_output();
    let handler = handler(None, bubble, &[]);

    env::set_env("SYMFONY_CONSOLE_LOG_CHANNELS", Some(&channels.join(", ")));
    let result = handler.on_command(&command_event("foo", &output));
    env::set_env("SYMFONY_CONSOLE_LOG_CHANNELS", None);

    result.map(|()| handler)
}

/// `RecordFactory::create(Level::Info, 'My info message', $channel)`.
fn channel_record(channel: &str) -> LogRecord {
    RecordFactory {
        level: Level::Info,
        message: "My info message".to_owned(),
        channel: channel.to_owned(),
        ..RecordFactory::default()
    }
    .create()
}

#[rstest]
#[case::no_channel_selected(&[], "app", true)]
#[case::the_channel_is_included(&["app"], "app", true)]
#[case::another_channel_is_included(&["app"], "doctrine", false)]
#[case::the_channel_is_one_of_the_included_ones(&["app", "doctrine"], "doctrine", true)]
#[case::the_channel_is_excluded(&["!event"], "event", false)]
#[case::another_channel_is_excluded(&["!event"], "app", true)]
#[case::the_channel_is_one_of_the_excluded_ones(&["!event", "!php"], "php", false)]
fn testChannelFiltering(
    #[case] channels: &[&str],
    #[case] channel: &str,
    #[case] is_handling: bool,
) {
    let handler = create_handler(channels, true).unwrap();

    assert_eq!(
        is_handling,
        handler.is_handling(&channel_record(channel)),
        "SYMFONY_CONSOLE_LOG_CHANNELS selects the channels written to the console"
    );
}

#[rstest]
#[case::an_excluded_channel_after_an_included_one(&["app", "!event"])]
#[case::an_included_channel_after_an_excluded_one(&["!event", "app"])]
fn testIncludedAndExcludedChannelsCannotBeCombined(#[case] channels: &[&str]) {
    let error = create_handler(channels, true).unwrap_err();

    assert_eq!("InvalidArgumentException", error.class);
    assert_eq!(
        "Cannot combine included and excluded channels in \"SYMFONY_CONSOLE_LOG_CHANNELS\".",
        error.message.to_string_lossy()
    );
}

#[test]
fn testChannelsAreNotReadWhenTheHandlerIsBuilt() {
    env::set_env("SYMFONY_CONSOLE_LOG_CHANNELS", Some("!app"));
    let handler = handler(Some(debug_buffered_output().1), true, &[]);
    env::set_env("SYMFONY_CONSOLE_LOG_CHANNELS", None);

    assert!(
        handler.is_handling(&channel_record("app")),
        "the channels are only read when a command runs, so building the logger for a web request cannot fail on them"
    );
}

#[test]
fn testChannelFilteringAllowsPropagation() {
    let console_handler: SharedHandler = Arc::new(create_handler(&["app"], false).unwrap());
    let sibling = Arc::new(TestHandler::new(Level::Debug, true).unwrap());
    let logger = Logger::with(
        "doctrine",
        vec![console_handler, Arc::clone(&sibling) as SharedHandler],
        Vec::new(),
        None,
        None,
    );

    logger
        .add_record(Level::Warning, "hello", PhpArray::new(), None)
        .unwrap();

    assert!(
        sibling.has_records(Level::Warning).unwrap(),
        "sibling handler must still receive the records of the channels filtered out of the console"
    );
}
