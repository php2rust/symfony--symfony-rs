//! `ListCommandTest`.
//!
//! Upstream: symfony/console Tests/Command/ListCommandTest.php Tests/Fixtures/FooCommand.php Tests/Fixtures/Foo6Command.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a panic is a test failure"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::{Application, SharedCommand};
use php2rs_rustfony_console::command::command::Command;
use php2rs_rustfony_console::input::input_option::{InputOption, VALUE_REQUIRED};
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

/// `new \Foo6Command()`.
fn foo6() -> SharedCommand {
    let mut command = Command::new(None, None).unwrap();
    command
        .set_name("0foo:bar")
        .unwrap()
        .set_description("0foo:bar command");
    SharedCommand::new(command)
}

/// `$commandTester->execute(['command' => $command->getName()] + $input)`
/// on the application's `list` command.
fn execute_list(
    application: &mut Application,
    extra: &[(&str, Value)],
    options: ExecuteOptions,
) -> Result<String, ConsoleError> {
    let command = application.get("list")?;
    let name = command.name().unwrap_or_default();
    let mut tester = CommandTester::new(command);
    let mut pairs = vec![("command", Value::from(name.as_str()))];
    pairs.extend(extra.iter().cloned());
    tester.execute(input(&pairs), options)?;
    tester.get_display(true)
}

#[test]
fn testExecuteListsCommands() -> R {
    let mut application = Application::default();
    let display = execute_list(&mut application, &[], undecorated())?;

    let pattern = fancy_regex::Regex::new(r"help\s{2,}Display help for a command").unwrap();
    assert!(
        pattern.is_match(&display).unwrap(),
        "->execute() returns a list of available commands"
    );
    Ok(())
}

#[test]
fn testExecuteListsCommandsWithXmlOption() -> R {
    let mut application = Application::default();
    let display = execute_list(
        &mut application,
        &[("--format", "xml".into())],
        ExecuteOptions::default(),
    )?;
    assert!(
        display.contains(r#"<command id="list" name="list" hidden="0">"#),
        "->execute() returns a list of available commands in XML if --xml is passed"
    );
    Ok(())
}

#[test]
fn testExecuteListsCommandsWithRawOption() -> R {
    let mut application = Application::default();
    let display = execute_list(
        &mut application,
        &[("--raw", true.into())],
        ExecuteOptions::default(),
    )?;
    let output = concat!(
        "completion   Dump the shell completion script\n",
        "help         Display help for a command\n",
        "list         List commands\n",
    );

    assert_eq!(output, display);
    Ok(())
}

#[test]
fn testExecuteListsCommandsWithNamespaceArgument() -> R {
    let mut application = Application::default();
    application.add_command(foo())?;
    let display = execute_list(
        &mut application,
        &[("namespace", "foo".into()), ("--raw", true.into())],
        ExecuteOptions::default(),
    )?;
    let output = "foo:bar   The foo:bar command\n";

    assert_eq!(output, display);
    Ok(())
}

#[test]
fn testExecuteListsCommandsOrder() -> R {
    let mut application = Application::default();
    application.add_command(foo6())?;
    let display = execute_list(&mut application, &[], undecorated())?;
    let output = concat!(
        "Console Tool\n",
        "\n",
        "Usage:\n",
        "  command [options] [arguments]\n",
        "\n",
        "Options:\n",
        "  -h, --help            Display help for the given command. When no command is given display help for the list command\n",
        "      --silent          Do not output any message\n",
        "  -q, --quiet           Only errors are displayed. All other output is suppressed\n",
        "  -V, --version         Display this application version\n",
        "      --ansi|--no-ansi  Force (or disable --no-ansi) ANSI output\n",
        "  -n, --no-interaction  Do not ask any interactive question\n",
        "  -v|vv|vvv, --verbose  Increase the verbosity of messages: 1 for normal output, 2 for more verbose output and 3 for debug\n",
        "\n",
        "Available commands:\n",
        "  completion  Dump the shell completion script\n",
        "  help        Display help for a command\n",
        "  list        List commands\n",
        " 0foo\n",
        "  0foo:bar    0foo:bar command",
    );

    assert_eq!(output, display.trim());
    Ok(())
}

#[test]
fn testExecuteListsCommandsOrderRaw() -> R {
    let mut application = Application::default();
    application.add_command(foo6())?;
    let display = execute_list(
        &mut application,
        &[("--raw", true.into())],
        ExecuteOptions::default(),
    )?;
    let output = concat!(
        "completion   Dump the shell completion script\n",
        "help         Display help for a command\n",
        "list         List commands\n",
        "0foo:bar     0foo:bar command",
    );

    assert_eq!(output, display.trim());
    Ok(())
}

/// `provideCompletionSuggestions()`.
const PROVIDE_COMPLETION_SUGGESTIONS: &[(&str, &[&str], &[&str])] = &[
    (
        "option --format",
        &["--format", ""],
        &["txt", "xml", "json", "md", "rst"],
    ),
    ("namespace", &[""], &["_global", "foo"]),
    ("namespace started", &["f"], &["_global", "foo"]),
];

#[test]
fn testComplete() -> R {
    for (name, input, expected_suggestions) in PROVIDE_COMPLETION_SUGGESTIONS {
        let mut application = Application::default();
        application.add_command(foo())?;
        let tester = CommandCompletionTester::new(application.get("list")?);
        let suggestions = tester.complete(input)?;
        assert_eq!(*expected_suggestions, suggestions.as_slice(), "{name}");
    }
    Ok(())
}

#[test]
fn testExecuteDescribesCompleteCommandWithConflictingApplicationOption() -> R {
    let mut application = Application::default();
    application.with_definition(|definition| {
        definition.add_option(InputOption::simple(
            "config",
            Some("c"),
            Some(VALUE_REQUIRED),
            "",
        )?)
    })?;

    for format in ["json", "xml"] {
        // assertCommandIsSuccessful(): execute_list() gives an error otherwise
        let display = execute_list(
            &mut application,
            &[("--format", format.into())],
            ExecuteOptions::default(),
        )?;
        assert!(display.contains("_complete"), "{format}: {display}");
    }
    Ok(())
}
