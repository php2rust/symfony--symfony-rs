//! `Tests\Command`, with a `CommandTester` helper.
//!
//! Upstream: none

mod generate_ulid_command_test;
mod generate_uuid_command_test;
mod inspect_ulid_command_test;
mod inspect_uuid_command_test;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::Application;
use symfony_console::command::command::Command;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

/// A value of the `execute()` input: a string, or `null` for a flag.
pub(crate) enum Arg<'a> {
    S(&'a str),
    Null,
}

/// `$commandTester->execute($input)` on a new tester of `command`: the
/// status and `getDisplay()`.
pub(crate) fn execute(command: Command, entries: &[(&str, Arg<'_>)]) -> (i64, String) {
    let mut tester = CommandTester::new(command);
    let status = run(&mut tester, entries);
    (status, display(&mut tester))
}

/// `$commandTester->execute($input)`.
pub(crate) fn run(tester: &mut CommandTester, entries: &[(&str, Arg<'_>)]) -> i64 {
    let mut input = PhpArray::new();
    for (key, value) in entries {
        input.insert(
            *key,
            match value {
                Arg::S(text) => Value::string(*text),
                Arg::Null => Value::Null,
            },
        );
    }
    tester
        .execute(input, ExecuteOptions::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
}

/// `$commandTester->getDisplay(true)`.
pub(crate) fn display(tester: &mut CommandTester) -> String {
    tester.get_display(true).unwrap_or_else(|e| panic!("{e:?}"))
}

/// `testComplete()`: the application's `$name` command completed.
pub(crate) fn complete(command: Command, name: &str, input: &[&str]) -> Vec<String> {
    let mut application = Application::default();
    application
        .add_command(command)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let command = application.find(name).unwrap_or_else(|e| panic!("{e:?}"));
    CommandCompletionTester::new(command)
        .complete(input)
        .unwrap_or_else(|e| panic!("{e:?}"))
}
