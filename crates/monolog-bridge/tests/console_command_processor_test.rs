//! Port of Symfony\Bridge\Monolog\Tests\Processor\ConsoleCommandProcessorTest.php
//!
//! The stubbed `InputInterface` (fixed `getArguments()` and `getOptions()`)
//! is an `ArrayInput` bound to a definition with one `test` argument and
//! one `test` option. `testCommandDataFollowsANestedCommandRun` runs the
//! nested command through a second `Application` on the same dispatcher: a
//! Rust `Application` cannot run again while it runs a command, and the
//! processor only sees the dispatcher's events.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Processor/ConsoleCommandProcessorTest.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use monolog::LogRecord;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_monolog_bridge::processor::ConsoleCommandProcessor;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::command::command::{Code, Command};
use symfony_console::console_events;
use symfony_console::event::console_event::ConsoleEvent;
use symfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use symfony_console::event::event_output::EventOutput;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::InputArgument;
use symfony_console::input::input_definition::InputDefinition;
use symfony_console::input::input_option::{InputOption, Shortcut};
use symfony_console::output::null_output::NullOutput;
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface, EventSubscriber, Listener,
};

use crate::record_factory::create;

const TEST_NAME: &str = "some:test";

/// `self::TEST_ARGUMENTS`.
fn test_arguments() -> PhpArray {
    php_array!["test" => "argument"]
}

/// `self::TEST_OPTIONS`.
fn test_options() -> PhpArray {
    php_array!["test" => "option"]
}

/// The stubbed input: `getArguments()` is `TEST_ARGUMENTS` and
/// `getOptions()` is `TEST_OPTIONS`.
fn stub_input() -> Input {
    let definition = InputDefinition::new(vec![
        InputArgument::new("test", None, "", Value::Null, SuggestedValues::None)
            .unwrap()
            .into(),
        InputOption::new(
            "test",
            Shortcut::None,
            Some(symfony_console::input::input_option::VALUE_REQUIRED),
            "",
            Value::Null,
            SuggestedValues::None,
        )
        .unwrap()
        .into(),
    ])
    .unwrap();
    Input::array(
        php_array!["test" => "argument", "--test" => "option"],
        Some(definition),
    )
    .unwrap()
}

/// `getConsoleEvent($name)`.
fn get_console_event(name: &str) -> ConsoleEvent {
    let command = SharedCommand::new(Command::new(Some(name), None).unwrap());
    ConsoleEvent::new(
        Some(command),
        stub_input(),
        EventOutput::of(&mut NullOutput::new()),
    )
}

/// `$record['extra']['command']`.
fn command(record: &LogRecord) -> PhpArray {
    match record.extra.get(&Key::from("command")) {
        Some(Value::Array(command)) => command.clone(),
        other => panic!("no command data: {other:?}"),
    }
}

/// `$record['extra']['command']['name']`.
fn command_name(record: &LogRecord) -> Value {
    command(record).get(&Key::from("name")).cloned().unwrap()
}

#[test]
fn testProcessor() {
    let processor = ConsoleCommandProcessor::default();
    processor.add_command_data(&get_console_event(TEST_NAME));

    let record = processor.invoke(create());

    assert_eq!(
        php_array!["name" => TEST_NAME, "arguments" => test_arguments()],
        command(&record)
    );
}

#[test]
fn testProcessorWithOptions() {
    let processor = ConsoleCommandProcessor::new(true, true);
    processor.add_command_data(&get_console_event(TEST_NAME));

    let record = processor.invoke(create());

    assert_eq!(
        php_array!["name" => TEST_NAME, "arguments" => test_arguments(), "options" => test_options()],
        command(&record)
    );
}

#[test]
fn testProcessorDoesNothingWhenNotInConsole() {
    let processor = ConsoleCommandProcessor::new(true, true);
    let record = processor.invoke(create());

    assert_eq!(PhpArray::new(), record.extra);
}

#[test]
fn testCommandDataSurvivesReset() {
    let processor = ConsoleCommandProcessor::default();
    processor.add_command_data(&get_console_event(TEST_NAME));
    processor.reset();

    let record = processor.invoke(create());

    assert_eq!(Value::from(TEST_NAME), command_name(&record));
}

#[test]
fn testCommandDataIsRemovedWhenCommandTerminates() {
    let processor = ConsoleCommandProcessor::default();
    processor.add_command_data(&get_console_event(TEST_NAME));
    processor.remove_command_data();

    assert_eq!(PhpArray::new(), processor.invoke(create()).extra);

    processor.remove_command_data();

    assert_eq!(PhpArray::new(), processor.invoke(create()).extra);
}

#[test]
fn testCommandDataIsRestoredWhenNestedCommandTerminates() {
    let processor = ConsoleCommandProcessor::default();
    processor.add_command_data(&get_console_event(TEST_NAME));
    processor.add_command_data(&get_console_event("some:nested"));

    assert_eq!(
        Value::from("some:nested"),
        command_name(&processor.invoke(create()))
    );

    processor.remove_command_data();

    assert_eq!(
        Value::from(TEST_NAME),
        command_name(&processor.invoke(create()))
    );
}

#[test]
fn testCommandDataOfNestedCommandSurvivesReset() {
    let processor = ConsoleCommandProcessor::default();
    processor.add_command_data(&get_console_event(TEST_NAME));
    processor.add_command_data(&get_console_event("some:nested"));
    processor.reset();

    assert_eq!(
        Value::from("some:nested"),
        command_name(&processor.invoke(create()))
    );
}

type Records = Arc<Mutex<HashMap<String, LogRecord>>>;

/// `$capture($key)`: the processor's record, kept under `$key`.
fn capture(processor: &ConsoleCommandProcessor, records: &Records, key: &str) {
    records
        .lock()
        .unwrap()
        .insert(key.to_owned(), processor.invoke(create()));
}

/// An application that runs `commands` on `dispatcher`, without exiting
/// or catching exceptions.
fn application(dispatcher: &Arc<EventDispatcher>, commands: Vec<SharedCommand>) -> Application {
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);
    application.set_dispatcher(Arc::clone(dispatcher) as _);
    application.add_commands(commands).unwrap();
    application
}

/// `$application->run(new ArrayInput(['command' => $name]), new NullOutput())`.
fn run(application: &mut Application, name: &str) {
    let mut input = Input::array(php_array!["command" => name], None).unwrap();
    application.run(&mut input, &mut NullOutput::new()).unwrap();
}

/// `(new Command($name))->setCode($code)`.
fn command_with_code(name: &str, code: impl Fn() + Send + Sync + 'static) -> SharedCommand {
    let code = Code::Closure(Arc::new(move |_, _| {
        code();
        Ok(0)
    }));
    let mut command = Command::new(Some(name), None).unwrap();
    command.set_code(code);
    SharedCommand::new(command)
}

#[test]
fn testCommandDataFollowsANestedCommandRun() {
    let processor = Arc::new(ConsoleCommandProcessor::default());
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_subscriber(Arc::clone(&processor) as Arc<dyn EventSubscriber>)
        .unwrap();
    let records = Records::default();

    let (p, r) = (Arc::clone(&processor), Arc::clone(&records));
    dispatcher
        .add_listener(
            console_events::TERMINATE,
            Listener::closure(move |event, _, _| {
                let event = event.downcast_ref::<ConsoleTerminateEvent>().unwrap();
                let name = event.get_command().and_then(SharedCommand::name).unwrap();
                capture(&p, &r, &format!("terminate of {name}"));
                Ok(())
            }),
            -255,
        )
        .unwrap();

    let (p, r) = (Arc::clone(&processor), Arc::clone(&records));
    let nested = move || {
        command_with_code("some:nested", {
            let (p, r) = (Arc::clone(&p), Arc::clone(&r));
            move || capture(&p, &r, "inside the nested command")
        })
    };
    let (p, r, d) = (
        Arc::clone(&processor),
        Arc::clone(&records),
        Arc::clone(&dispatcher),
    );
    let outer = command_with_code(TEST_NAME, move || {
        capture(&p, &r, "before the nested command");
        run(&mut application(&d, vec![nested()]), "some:nested");
        capture(&p, &r, "after the nested command");
    });

    run(&mut application(&dispatcher, vec![outer]), TEST_NAME);
    capture(&processor, &records, "after the outer command");

    let records = records.lock().unwrap();
    let name = |key: &str| command_name(&records[key]);
    assert_eq!(Value::from(TEST_NAME), name("before the nested command"));
    assert_eq!(
        Value::from("some:nested"),
        name("inside the nested command")
    );
    assert_eq!(Value::from("some:nested"), name("terminate of some:nested"));
    assert_eq!(Value::from(TEST_NAME), name("after the nested command"));
    assert_eq!(
        Value::from(TEST_NAME),
        name(&format!("terminate of {TEST_NAME}"))
    );
    assert_eq!(PhpArray::new(), records["after the outer command"].extra);
}
