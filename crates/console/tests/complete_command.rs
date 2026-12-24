//! `CompleteCommandTest` and `DumpCompletionCommandTest`, with upstream's
//! names and assertions; a data provider's cases are rstest cases.
//!
//! Upstream: symfony/console Tests/Command/CompleteCommandTest.php Tests/Command/DumpCompletionCommandTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::{Application, SharedCommand};
use php2rs_rustfony_console::command::command::{Command, CommandHandler};
use php2rs_rustfony_console::command::default_commands::{
    COMPLETION_API_VERSION, CompleteCommand, CompletionOutputFactory, DumpCompletionCommand,
};
use php2rs_rustfony_console::completion::completion_input::CompletionInput;
use php2rs_rustfony_console::completion::output::bash_completion_output::BashCompletionOutput;
use php2rs_rustfony_console::completion::suggestion::CompletionSuggestions;
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input_argument::{self};
use php2rs_rustfony_console::input::input_option::{InputOption, Shortcut, VALUE_REQUIRED};
use php2rs_rustfony_console::output::output::VERBOSITY_DEBUG;
use php2rs_rustfony_console::tester::command_completion_tester::CommandCompletionTester;
use php2rs_rustfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use php2rs_rustfony_console::tester::constraint::{CommandIsSuccessful, Constraint};
use rstest::rstest;

type R = Result<(), ConsoleError>;

/// `CompleteCommandTest_HelloCommand`.
struct HelloCommand;

impl CommandHandler for HelloCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\Command\\CompleteCommandTest_HelloCommand"
    }

    fn configure(&mut self, command: &mut Command) -> R {
        command.set_name("hello")?;
        command.set_aliases(["ahoy", "h", "ahah"])?;
        command.set_description("Hello test command");
        command.add_argument(
            "name",
            Some(input_argument::REQUIRED),
            "",
            Value::Null,
            SuggestedValues::None,
        )?;
        Ok(())
    }

    fn complete(
        &mut self,
        command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> R {
        if input.must_suggest_argument_values_for("name") {
            suggestions.suggest_values(&["Fabien".into(), "Robin".into(), "Wouter".into()]);

            return Ok(());
        }

        command.complete_from_definition(input, suggestions)
    }
}

/// `setUp()`: the command's application has `hello` and a
/// `--global-option` with suggested values.
struct Fixture {
    /// `$this->application`.
    #[expect(dead_code, reason = "kept as setUp() keeps it")]
    application: Application,
    tester: CommandTester,
}

fn set_up(completion_outputs: Vec<(String, CompletionOutputFactory)>) -> Fixture {
    let mut application = Application::default();
    application
        .add_command(Command::with_handler(HelloCommand, None).unwrap())
        .unwrap();
    application
        .with_definition(|definition| {
            definition.add_option(InputOption::new(
                "global-option",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "",
                Value::Null,
                SuggestedValues::list(["foo", "bar", "baz"]),
            )?)
        })
        .unwrap();

    let mut command =
        Command::with_handler(CompleteCommand::new(completion_outputs), None).unwrap();
    command.set_application(Some(application.handle().clone()));
    let tester = CommandTester::new(SharedCommand::new(command));
    Fixture {
        application,
        tester,
    }
}

/// An input array: `--input` takes a list of tokens.
fn input(pairs: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, value.clone());
    }
    array
}

fn tokens(tokens: &[&str]) -> Value {
    let mut array = PhpArray::new();
    for token in tokens {
        array.push(Value::from(*token)).expect("push");
    }
    Value::Array(array)
}

impl Fixture {
    /// `execute($input)`: run in verbose mode to assert exceptions.
    fn execute(&mut self, mut input: PhpArray) -> Result<i64, ConsoleError> {
        if !input.is_empty() {
            for (key, value) in [
                ("--shell", Value::from("bash")),
                ("--api-version", Value::from(COMPLETION_API_VERSION)),
            ] {
                if input.get(&key.into()).is_none() {
                    input.insert(key, value);
                }
            }
        }
        self.tester.execute(
            input,
            ExecuteOptions {
                verbosity: Some(VERBOSITY_DEBUG),
                ..ExecuteOptions::default()
            },
        )
    }
}

#[test]
fn testRequiredShellOption() {
    let mut fixture = set_up(Vec::new());
    let error = fixture.execute(PhpArray::new()).expect_err("an exception");
    assert_eq!("The \"--shell\" option must be set.", error.message());
}

#[test]
fn testUnsupportedShellOption() {
    let mut fixture = set_up(Vec::new());
    let error = fixture
        .execute(input(&[("--shell", "unsupported".into())]))
        .expect_err("an exception");
    assert_eq!(
        "Shell completion is not supported for your shell: \"unsupported\" (supported: \"bash\", \"fish\", \"zsh\").",
        error.message()
    );
}

#[test]
fn testAdditionalShellSupport() -> R {
    let factory: CompletionOutputFactory = || Box::new(BashCompletionOutput);
    let mut fixture = set_up(vec![("supported".to_owned(), factory)]);

    fixture.execute(input(&[
        ("--shell", "supported".into()),
        ("--current", "1".into()),
        ("--input", tokens(&["bin/console"])),
    ]))?;

    // verify that the default set of shells is still supported
    fixture.execute(input(&[
        ("--shell", "bash".into()),
        ("--current", "1".into()),
        ("--input", tokens(&["bin/console"])),
    ]))?;
    Ok(())
}

#[rstest]
#[case::no_current(&[], &[], Some("The \"--current\" option must be set and it must be an integer"))]
#[case::current_not_integer(&[("--current", "a")], &[], Some("The \"--current\" option must be set and it must be an integer"))]
#[case::current_1(&[("--current", "1")], &["bin/console"], None)]
#[case::current_2_too_far(&[("--current", "2")], &["bin/console"], Some("Current index is invalid, it must be the number of input tokens or one more."))]
#[case::current_1_two_tokens(&[("--current", "1")], &["bin/console", "cache:clear"], None)]
#[case::current_2_two_tokens(&[("--current", "2")], &["bin/console", "cache:clear"], None)]
fn testInputAndCurrentOptionValidation(
    #[case] options: &[(&str, &str)],
    #[case] input_tokens: &[&str],
    #[case] exception_message: Option<&str>,
) {
    let mut fixture = set_up(Vec::new());
    let mut pairs: Vec<(&str, Value)> =
        options.iter().map(|(k, v)| (*k, Value::from(*v))).collect();
    if !input_tokens.is_empty() {
        pairs.push(("--input", tokens(input_tokens)));
    }
    pairs.push(("--shell", "bash".into()));

    let result = fixture.execute(input(&pairs));
    if let Some(message) = exception_message {
        let error = result.expect_err("an exception");
        assert!(error.message().contains(message), "{}", error.message());
    } else {
        let status = result.expect("no exception");
        assert!(CommandIsSuccessful.evaluate(&status, "", true).unwrap());
    }
}

#[rstest]
#[case::empty(&["bin/console"], &["help", "list", "completion", "hello", "ahoy", "h", "ahah"])]
#[case::partial(&["bin/console", "he"], &["help", "list", "completion", "hello", "ahoy", "h", "ahah"])]
#[case::complete_shortcut_name(&["bin/console", "hell"], &["hello"])]
#[case::complete_aliases(&["bin/console", "ah"], &["ahoy"])]
#[case::short_alias_completes_to_name(&["bin/console", "h"], &["hello"])]
#[case::ambiguous_of_same_command_completes_to_first_match(&["bin/console", "ah"], &["ahoy"])]
fn testCompleteCommandName(#[case] input_tokens: &[&str], #[case] suggestions: &[&str]) -> R {
    let mut fixture = set_up(Vec::new());
    fixture.execute(input(&[
        ("--current", "1".into()),
        ("--input", tokens(input_tokens)),
    ]))?;
    assert_eq!(
        format!("{}\n", suggestions.join("\n")),
        fixture.tester.get_display(false)?
    );
    Ok(())
}

const DEFINITION: &[&str] = &[
    "--help",
    "--silent",
    "--quiet",
    "--verbose",
    "--version",
    "--ansi",
    "--no-ansi",
    "--no-interaction",
    "--global-option",
];
const NAMES: &[&str] = &["Fabien", "Robin", "Wouter"];
const GLOBAL_OPTION_VALUES: &[&str] = &["foo", "bar", "baz"];

#[rstest]
#[case::definition(&["bin/console", "hello", "-"], DEFINITION)]
#[case::custom(&["bin/console", "hello"], NAMES)]
#[case::definition_aliased(&["bin/console", "ahoy", "-"], DEFINITION)]
#[case::custom_aliased(&["bin/console", "ahoy"], NAMES)]
#[case::custom_aliased_input(&["bin/console", "ahoy", "Fa"], NAMES)]
#[case::global_option_values(&["bin/console", "--global-option"], GLOBAL_OPTION_VALUES)]
#[case::global_option_with_command_values(&["bin/console", "ahoy", "--global-option"], GLOBAL_OPTION_VALUES)]
fn testCompleteCommandInputDefinition(
    #[case] input_tokens: &[&str],
    #[case] suggestions: &[&str],
) -> R {
    let mut fixture = set_up(Vec::new());
    fixture.execute(input(&[
        ("--current", "2".into()),
        ("--input", tokens(input_tokens)),
    ]))?;
    assert_eq!(
        format!("{}\n", suggestions.join("\n")),
        fixture.tester.get_display(false)?
    );
    Ok(())
}

#[rstest]
#[case::shell(&[""], &["bash", "fish", "zsh"])]
fn testComplete(#[case] input: &[&str], #[case] expected_suggestions: &[&str]) -> R {
    let tester = CommandCompletionTester::new(SharedCommand::new(Command::with_handler(
        DumpCompletionCommand,
        None,
    )?));
    let suggestions = tester.complete(input)?;

    assert_eq!(expected_suggestions, suggestions.as_slice());
    Ok(())
}
