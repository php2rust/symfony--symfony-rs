//! `HelpCommandTest`.
//!
//! Upstream: symfony/console Tests/Command/HelpCommandTest.php Tests/Fixtures/FooCommand.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a panic is a test failure"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::{Application, SharedCommand};
use php2rs_rustfony_console::command::command::Command;
use php2rs_rustfony_console::command::default_commands::{HelpCommand, ListCommand};
use php2rs_rustfony_console::tester::command_completion_tester::CommandCompletionTester;
use php2rs_rustfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

type R = Result<(), ConsoleError>;

fn input(pairs: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, value.clone());
    }
    array
}

fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

fn help_command() -> Command {
    Command::with_handler(HelpCommand::default(), None).unwrap()
}

fn list_command() -> SharedCommand {
    SharedCommand::new(Command::with_handler(ListCommand::default(), None).unwrap())
}

/// `new \FooCommand()`: its name, alias and description.
fn foo() -> SharedCommand {
    let mut command = Command::new(None, None).unwrap();
    command
        .set_name("foo:bar")
        .unwrap()
        .set_description("The foo:bar command")
        .set_aliases(["afoobar"])
        .unwrap();
    SharedCommand::new(command)
}

#[test]
fn testExecuteForCommandAlias() -> R {
    let mut command = help_command();
    command.set_application(Some(Application::default().handle().clone()));
    let mut command_tester = CommandTester::new(command);
    command_tester.execute(input(&[("command_name", "li".into())]), undecorated())?;
    let display = command_tester.get_display(false)?;
    assert!(
        display.contains("list [options] [--] [<namespace>]"),
        "->execute() returns a text help for the given command alias"
    );
    assert!(
        display.contains("format=FORMAT"),
        "->execute() returns a text help for the given command alias"
    );
    assert!(
        display.contains("raw"),
        "->execute() returns a text help for the given command alias"
    );
    Ok(())
}

#[test]
fn testExecuteForCommand() -> R {
    let mut command = help_command();
    command
        .handler_mut::<HelpCommand>()
        .unwrap()
        .set_command(list_command());
    let mut command_tester = CommandTester::new(command);
    command_tester.execute(PhpArray::new(), undecorated())?;
    let display = command_tester.get_display(false)?;
    assert!(
        display.contains("list [options] [--] [<namespace>]"),
        "->execute() returns a text help for the given command"
    );
    assert!(
        display.contains("format=FORMAT"),
        "->execute() returns a text help for the given command"
    );
    assert!(
        display.contains("raw"),
        "->execute() returns a text help for the given command"
    );
    Ok(())
}

#[test]
fn testExecuteForCommandWithXmlOption() -> R {
    let mut command = help_command();
    command
        .handler_mut::<HelpCommand>()
        .unwrap()
        .set_command(list_command());
    let mut command_tester = CommandTester::new(command);
    command_tester.execute(
        input(&[("--format", "xml".into())]),
        ExecuteOptions::default(),
    )?;
    assert!(
        command_tester.get_display(false)?.contains("<command"),
        "->execute() returns an XML help text if --xml is passed"
    );
    Ok(())
}

#[test]
fn testExecuteForApplicationCommand() -> R {
    let mut application = Application::default();
    let mut command_tester = CommandTester::new(application.get("help")?);
    command_tester.execute(
        input(&[("command_name", "list".into())]),
        ExecuteOptions::default(),
    )?;
    let display = command_tester.get_display(false)?;
    assert!(
        display.contains("list [options] [--] [<namespace>]"),
        "->execute() returns a text help for the given command"
    );
    assert!(
        display.contains("format=FORMAT"),
        "->execute() returns a text help for the given command"
    );
    assert!(
        display.contains("raw"),
        "->execute() returns a text help for the given command"
    );
    Ok(())
}

#[test]
fn testExecuteForApplicationCommandWithXmlOption() -> R {
    let mut application = Application::default();
    let mut command_tester = CommandTester::new(application.get("help")?);
    command_tester.execute(
        input(&[("command_name", "list".into()), ("--format", "xml".into())]),
        ExecuteOptions::default(),
    )?;
    let display = command_tester.get_display(false)?;
    assert!(
        display.contains("list [--raw] [--format FORMAT] [--short] [--] [&lt;namespace&gt;]"),
        "->execute() returns a text help for the given command"
    );
    assert!(
        display.contains("<command"),
        "->execute() returns an XML help text if --format=xml is passed"
    );
    Ok(())
}

/// `provideCompletionSuggestions()`.
const PROVIDE_COMPLETION_SUGGESTIONS: &[(&str, &[&str], &[&str])] = &[
    (
        "option --format",
        &["--format", ""],
        &["txt", "xml", "json", "md", "rst"],
    ),
    ("nothing", &[""], &["completion", "help", "list", "foo:bar"]),
    (
        "command_name",
        &["f"],
        &["completion", "help", "list", "foo:bar"],
    ),
];

#[test]
fn testComplete() -> R {
    for (name, input, expected_suggestions) in PROVIDE_COMPLETION_SUGGESTIONS {
        let mut application = Application::default();
        application.add_command(foo())?;
        let tester = CommandCompletionTester::new(application.get("help")?);
        let suggestions = tester.complete(input)?;
        assert_eq!(*expected_suggestions, suggestions.as_slice(), "{name}");
    }
    Ok(())
}
