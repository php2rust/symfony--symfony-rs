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
use php2rs_rustfony_console::application::{Application, SharedCommand};
use php2rs_rustfony_console::command::command::{Command, CommandHandler};
use php2rs_rustfony_console::command::default_commands::{
    COMPLETION_API_VERSION, CompleteCommand, CompletionOutputFactory, DumpCompletionCommand,
};
use php2rs_rustfony_console::completion::completion_input::CompletionInput;
use php2rs_rustfony_console::completion::output::bash_completion_output::BashCompletionOutput;
use php2rs_rustfony_console::completion::suggestion::{CompletionSuggestions, Suggestion};
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input_argument::{self, InputArgument};
use php2rs_rustfony_console::input::input_definition::InputDefinition;
use php2rs_rustfony_console::input::input_option::{InputOption, Shortcut, VALUE_REQUIRED};
use php2rs_rustfony_console::output::output::VERBOSITY_DEBUG;
use php2rs_rustfony_console::tester::command_completion_tester::CommandCompletionTester;
use php2rs_rustfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use php2rs_rustfony_console::tester::constraint::{CommandIsSuccessful, Constraint};
use php2rs_rustfony_console::{ConsoleError, env};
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

/// `CompleteCommandTest_FileCommand`.
struct FileCommand;

impl CommandHandler for FileCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\Command\\CompleteCommandTest_FileCommand"
    }

    fn configure(&mut self, command: &mut Command) -> R {
        command.set_name("file")?;
        command.add_argument("file", None, "", Value::Null, SuggestedValues::None)?;
        command.add_option(
            "dir",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            "",
            Value::Null,
            SuggestedValues::None,
        )?;
        Ok(())
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> R {
        if input.must_suggest_argument_values_for("file") {
            suggestions
                .suggest_paths()
                .suggest_value(&Value::new_object(Suggestion::new(
                    "default",
                    "The default file",
                )));
        } else if input.must_suggest_option_values_for("dir") {
            suggestions.suggest_directories();
        }
        Ok(())
    }
}

#[rstest]
#[case::bash_paths("bash", &["bin/console", "file"], ":paths\ndefault\n")]
#[case::bash_directories("bash", &["bin/console", "file", "--dir"], ":directories\n\n")]
#[case::zsh_paths("zsh", &["bin/console", "file"], ":paths\ndefault\tThe default file\n")]
#[case::fish_paths("fish", &["bin/console", "file"], ":paths\ndefault\tThe default file")]
fn testCompletePaths(
    #[case] shell: &str,
    #[case] input_tokens: &[&str],
    #[case] display: &str,
) -> R {
    let mut fixture = set_up(Vec::new());
    fixture
        .application
        .add_command(Command::with_handler(FileCommand, None)?)?;

    let current = input_tokens.len().to_string();
    fixture.execute(input(&[
        ("--shell", shell.into()),
        ("--current", current.as_str().into()),
        ("--input", tokens(input_tokens)),
    ]))?;
    assert_eq!(display, fixture.tester.get_display(true)?);
    Ok(())
}

#[rstest]
#[case::api_version_1(Some(("--api-version", "1")))]
#[case::symfony_5_4_to_6_1(Some(("--symfony", "6.1")))]
#[case::no_version(None)]
fn testOldScriptsGetNoPathSuggestion(#[case] version: Option<(&str, &str)>) -> R {
    let mut fixture = set_up(Vec::new());
    fixture
        .application
        .add_command(Command::with_handler(FileCommand, None)?)?;

    let mut parameters = input(&[
        ("--shell", "bash".into()),
        ("--current", "2".into()),
        ("--input", tokens(&["bin/console", "file"])),
    ]);
    if let Some((name, version)) = version {
        parameters.insert(name, Value::from(version));
    }
    let status = fixture
        .tester
        .execute(parameters, ExecuteOptions::default())?;

    assert_eq!(0, status);
    assert_eq!("default\n", fixture.tester.get_display(true)?);
    Ok(())
}

#[test]
fn testUnsupportedApiVersion() -> R {
    let mut fixture = set_up(Vec::new());
    fixture.tester.execute(
        input(&[
            ("--shell", "bash".into()),
            ("--current", "1".into()),
            ("--input", tokens(&["bin/console"])),
            ("--api-version", "0.9".into()),
        ]),
        ExecuteOptions::default(),
    )?;

    assert_eq!(126, fixture.tester.get_status_code()?);
    let display = fixture.tester.get_display(false)?;
    assert!(
        display.contains(
            "Completion script version is not supported (\"0.9\" given, \">=1\" required)."
        ),
        "{display}"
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

/// Runs `completion` for the program `/app/bin/my-app`: the exit code, the
/// output and the error output.
fn dump_completion(shell: Option<&str>, guessed: Option<&str>) -> (i64, String, String) {
    env::set_server_argv(Some(vec!["/app/bin/my-app".to_owned()]));
    env::set_server("SHELL", guessed);
    let mut tester = CommandTester::new(SharedCommand::new(
        Command::with_handler(DumpCompletionCommand, None).unwrap(),
    ));
    let mut input = PhpArray::new();
    if let Some(shell) = shell {
        input.insert("shell", Value::from(shell));
    }
    tester.set_capture_stderr_separately(true);
    let exit_code = tester.execute(input, ExecuteOptions::default()).unwrap();
    env::set_server("SHELL", None);
    env::set_server_argv(None);
    (
        exit_code,
        tester.get_display(false).unwrap(),
        tester.get_error_output(false).unwrap(),
    )
}

/// Not upstream's.
#[rstest]
#[case::bash("bash", "complete -F _sf_my-app my-app\n")]
#[case::fish("fish", "complete -c 'my-app' -a '(_sf_my-app)' -f\n")]
#[case::zsh("zsh", "compdef _sf_my-app my-app\n")]
fn the_completion_script_names_the_program(#[case] shell: &str, #[case] end: &str) {
    let given = dump_completion(Some(shell), None);
    let guessed = dump_completion(None, Some(&format!("/usr/bin/{shell}")));
    assert_eq!(given, guessed);

    let (exit_code, script, error) = given;
    assert_eq!((0, ""), (exit_code, error.as_str()));
    assert!(script.contains(&format!("-a{COMPLETION_API_VERSION}")));
    assert!(!script.contains("{{"), "{script}");
    assert!(script.ends_with(end), "{script}");
}

/// Not upstream's.
#[test]
fn an_unsupported_shell_has_no_completion_script() {
    assert_eq!(
        (
            2,
            String::new(),
            "Detected shell \"tcsh\", which is not supported by Symfony shell completion (supported shells: \"bash\", \"fish\", \"zsh\").\n"
                .to_owned()
        ),
        dump_completion(None, Some("/bin/tcsh"))
    );
    assert_eq!(
        (
            2,
            String::new(),
            "Shell not detected, Symfony shell completion only supports \"bash\", \"fish\", \"zsh\").\n"
                .to_owned()
        ),
        dump_completion(None, None)
    );
}

/// `setUp()`'s command alone, on the application with `--global-option`.
fn complete_command() -> Result<(Application, Command), ConsoleError> {
    let application = set_up(Vec::new()).application;
    let mut command = Command::with_handler(CompleteCommand::new(Vec::new()), None)?;
    command.set_application(Some(application.handle().clone()));
    Ok((application, command))
}

fn new_option(
    name: &str,
    shortcut: Option<&str>,
    suggested: SuggestedValues,
) -> Result<InputOption, ConsoleError> {
    let shortcut = shortcut.map_or(Shortcut::None, Shortcut::One);
    InputOption::new(
        name,
        shortcut,
        Some(VALUE_REQUIRED),
        "",
        Value::Null,
        suggested,
    )
}

#[test]
fn testMergeApplicationDefinitionKeepsNativeArguments() -> R {
    let (_application, mut command) = complete_command()?;
    command.add_argument("native", None, "", Value::Null, SuggestedValues::None)?;

    for merge_args in [false, true, false, true] {
        command.merge_application_definition(merge_args)?;

        let names: Vec<&str> = command
            .get_definition()
            .get_arguments()
            .iter()
            .map(InputArgument::get_name)
            .collect();
        let expected: &[&str] = if merge_args {
            &["command", "native"]
        } else {
            &["native"]
        };
        assert_eq!(expected, names);
    }
    Ok(())
}

#[test]
fn testSetDefinitionClearsMergedDefinition() -> R {
    let (_application, mut command) = complete_command()?;
    let option = new_option("replacement", None, SuggestedValues::None)?;

    for as_array in [false, true] {
        command.merge_application_definition(true)?;
        let items = vec![option.clone().into()];
        if as_array {
            command.set_definition_items(items)?;
        } else {
            command.set_definition(InputDefinition::new(items)?);
        }

        assert_eq!(command.get_native_definition(), command.get_definition());
        assert!(command.get_definition().has_option("replacement"));
    }
    Ok(())
}

#[test]
fn testSetApplicationClearsMergedDefinition() -> R {
    let (_application, mut command) = complete_command()?;
    command.merge_application_definition(true)?;
    command.set_application(None);

    assert_eq!(command.get_native_definition(), command.get_definition());

    let application = Application::default();
    let option = new_option("other-global", None, SuggestedValues::None)?;
    application.with_definition(|definition| definition.add_option(option))?;
    command.set_application(Some(application.handle().clone()));

    assert_eq!(command.get_native_definition(), command.get_definition());

    command.merge_application_definition(true)?;

    assert!(command.get_definition().has_option("other-global"));
    assert!(!command.get_definition().has_option("global-option"));
    Ok(())
}

#[rstest]
#[case("config", Some("c"), "-c")]
#[case("config", Some("C|s"), "-s")]
#[case("shell", None, "--shell")]
fn testApplicationOptionConflictingWithOwnOption(
    #[case] name: &str,
    #[case] shortcut: Option<&str>,
    #[case] option_token: &str,
) -> R {
    let mut fixture = set_up(Vec::new());
    let option = new_option(name, shortcut, SuggestedValues::list(["foo", "bar"]))?;
    fixture
        .application
        .with_definition(|definition| definition.add_option(option))?;

    fixture.tester.execute(
        input(&[
            ("-s", "bash".into()),
            ("-a", "1".into()),
            ("-c", "2".into()),
            ("-i", tokens(&["bin/console", "hello", option_token])),
        ]),
        ExecuteOptions {
            verbosity: Some(VERBOSITY_DEBUG),
            ..ExecuteOptions::default()
        },
    )?;

    assert_eq!("foo\nbar\n", fixture.tester.get_display(false)?);
    Ok(())
}
