//! `CommandTest`, with upstream's names and assertions. The fixtures
//! (`TestCommand`, `InvokableTestCommand`, `MethodBasedTestCommand` and the
//! classes at the end of CommandTest.php) are handlers and `Code` values
//! written from them: their attributes become `AsCommand` values.
//!
//! Upstream: symfony/console Tests/Command/CommandTest.php Tests/Fixtures/TestCommand.php Tests/Fixtures/InvokableTestCommand.php Tests/Fixtures/MethodBasedTestCommand.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::Application;
use php2rs_rustfony_console::attribute::argument::Argument;
use php2rs_rustfony_console::attribute::as_command::AsCommand;
use php2rs_rustfony_console::attribute::option::Option as OptionAttribute;
use php2rs_rustfony_console::attribute::reflection::reflection_member::Parameter;
use php2rs_rustfony_console::command::command::{
    Code, CodeFn, Command, CommandHandler, Method, SUCCESS,
};
use php2rs_rustfony_console::command::invokable_command::Function;
use php2rs_rustfony_console::env::{server, set_server};
use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
use php2rs_rustfony_console::helper::formatter_helper::FormatterHelper;
use php2rs_rustfony_console::helper::helper_set::HelperInterface;
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::{InputArgument, OPTIONAL, REQUIRED};
use php2rs_rustfony_console::input::input_definition::InputDefinition;
use php2rs_rustfony_console::input::input_option::{
    DEPRECATED, InputOption, Shortcut, VALUE_NEGATABLE, VALUE_NONE, VALUE_OPTIONAL, VALUE_REQUIRED,
};
use php2rs_rustfony_console::output::null_output::NullOutput;
use php2rs_rustfony_console::output::output::OutputInterface;
use php2rs_rustfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use rstest::rstest;

type R = Result<(), ConsoleError>;

/// Tests/Fixtures/TestCommand.php.
struct TestCommand;

impl CommandHandler for TestCommand {
    fn class(&self) -> &'static str {
        "TestCommand"
    }

    fn configure(&mut self, command: &mut Command) -> R {
        command
            .set_name("namespace:name")?
            .set_aliases(["name"])?
            .set_description("description")
            .set_help("help");
        Ok(())
    }

    fn execute(
        &mut self,
        _: &mut Command,
        _: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        output.writeln("execute called")?;
        Ok(0)
    }

    fn interact(&mut self, _: &mut Command, _: &mut Input, output: &mut dyn OutputInterface) -> R {
        output.writeln("interact called")
    }
}

fn test_command() -> Result<Command, ConsoleError> {
    Command::with_handler(TestCommand, None)
}

fn no_options() -> ExecuteOptions {
    ExecuteOptions::default()
}

fn interactive(interactive: bool) -> ExecuteOptions {
    ExecuteOptions {
        interactive: Some(interactive),
        ..ExecuteOptions::default()
    }
}

fn success() -> CodeFn {
    Arc::new(|_: &mut Input, _: &mut dyn OutputInterface| Ok(SUCCESS))
}

/// Tests/Fixtures/InvokableTestCommand.php.
fn invokable_test_command() -> Code {
    Code::from(Method {
        class: "Symfony\\Component\\Console\\Tests\\Fixtures\\InvokableTestCommand".to_owned(),
        method: "__invoke".to_owned(),
        class_attribute: Some(AsCommand::with(
            "invokable:test",
            Some("desc"),
            &["inv-test"],
            false,
            Some("help me"),
            &["usage1", "usage2"],
        )),
        method_attribute: None,
        call: success(),
    })
}

/// Tests/Fixtures/MethodBasedTestCommand.php: `__invoke()` or a method
/// with its `#[AsCommand]`.
fn method_based_test_command(method: &str, attribute: Option<&str>) -> Code {
    Code::from(Method {
        class: "Symfony\\Component\\Console\\Tests\\Fixtures\\MethodBasedTestCommand".to_owned(),
        method: method.to_owned(),
        class_attribute: Some(AsCommand::new("app:cmd0")),
        method_attribute: attribute.map(AsCommand::new),
        call: success(),
    })
}

#[test]
fn testConstructor() -> R {
    let command = Command::new(Some("foo:bar"), None)?;
    assert_eq!(
        Some("foo:bar"),
        command.get_name(),
        "__construct() takes the command name as its first argument"
    );
    Ok(())
}

#[test]
fn testCommandNameCannotBeEmpty() -> R {
    let error = Application::default()
        .add_command(Command::new(None, None)?)
        .expect_err("LogicException");
    assert!(matches!(error, ConsoleError::Logic(_)));
    assert_eq!(
        "The command defined in \"Symfony\\Component\\Console\\Command\\Command\" cannot have an empty name.",
        error.message()
    );
    Ok(())
}

#[test]
fn testSetApplication() -> R {
    let application = Application::default();
    let mut command = test_command()?;
    command.set_application(Some(application.handle().clone()));
    assert!(
        command.get_application() == Some(application.handle()),
        "->setApplication() sets the current application"
    );
    assert_eq!(
        Some(&application.get_helper_set()),
        command.get_helper_set()
    );
    Ok(())
}

#[test]
fn testSetApplicationNull() -> R {
    let mut command = test_command()?;
    command.set_application(None);
    assert!(command.get_helper_set().is_none());
    Ok(())
}

#[test]
fn testSetGetDefinition() -> R {
    let mut command = test_command()?;
    let definition = InputDefinition::default();
    let ret: *const Command = command.set_definition(definition.clone());
    assert!(
        std::ptr::eq(ret, &raw const command),
        "->setDefinition() implements a fluent interface"
    );
    assert_eq!(
        &definition,
        command.get_definition(),
        "->setDefinition() sets the current InputDefinition instance"
    );
    command.set_definition_items(vec![
        InputArgument::simple("foo", None, "")?.into(),
        InputOption::simple("bar", None, None, "")?.into(),
    ])?;
    assert!(
        command.get_definition().has_argument("foo"),
        "->setDefinition() also takes an array of InputArguments and InputOptions as an argument"
    );
    assert!(
        command.get_definition().has_option("bar"),
        "->setDefinition() also takes an array of InputArguments and InputOptions as an argument"
    );
    command.set_definition(InputDefinition::default());
    Ok(())
}

#[test]
fn testAddArgument() -> R {
    let mut command = test_command()?;
    let ret: *const Command =
        command.add_argument("foo", None, "", Value::Null, SuggestedValues::None)?;
    assert!(
        std::ptr::eq(ret, &raw const command),
        "->addArgument() implements a fluent interface"
    );
    assert!(
        command.get_definition().has_argument("foo"),
        "->addArgument() adds an argument to the command"
    );
    Ok(())
}

#[test]
fn testAddArgumentFull() -> R {
    let mut command = test_command()?;
    command.add_argument(
        "foo",
        Some(OPTIONAL),
        "Description",
        Value::string("default"),
        SuggestedValues::list(["a", "b"]),
    )?;
    let argument = command.get_definition().get_argument("foo")?;
    assert_eq!("Description", argument.get_description());
    assert_eq!(&Value::string("default"), argument.get_default());
    assert!(argument.has_completion());
    Ok(())
}

#[test]
fn testAddOption() -> R {
    let mut command = test_command()?;
    let ret: *const Command = command.add_option(
        "foo",
        Shortcut::None,
        None,
        "",
        Value::Null,
        SuggestedValues::None,
    )?;
    assert!(
        std::ptr::eq(ret, &raw const command),
        "->addOption() implements a fluent interface"
    );
    assert!(
        command.get_definition().has_option("foo"),
        "->addOption() adds an option to the command"
    );
    Ok(())
}

#[test]
fn testAddOptionFull() -> R {
    let mut command = test_command()?;
    command.add_option(
        "foo",
        Shortcut::Many(&["f"]),
        Some(VALUE_OPTIONAL),
        "Description",
        Value::string("default"),
        SuggestedValues::list(["a", "b"]),
    )?;
    let option = command.get_definition().get_option("foo")?;
    assert_eq!(Some("f"), option.get_shortcut());
    assert_eq!("Description", option.get_description());
    assert_eq!(&Value::string("default"), option.get_default());
    assert!(option.has_completion());
    Ok(())
}

#[test]
fn testSetHidden() -> R {
    let mut command = test_command()?;
    command.set_hidden(true);
    assert!(command.is_hidden());
    Ok(())
}

#[test]
fn testGetNamespaceGetNameSetName() -> R {
    let mut command = test_command()?;
    assert_eq!(
        Some("namespace:name"),
        command.get_name(),
        "->getName() returns the command name"
    );
    command.set_name("foo")?;
    assert_eq!(
        Some("foo"),
        command.get_name(),
        "->setName() sets the command name"
    );

    let ret: *const Command = command.set_name("foobar:bar")?;
    assert!(
        std::ptr::eq(ret, &raw const command),
        "->setName() implements a fluent interface"
    );
    assert_eq!(
        Some("foobar:bar"),
        command.get_name(),
        "->setName() sets the command name"
    );
    Ok(())
}

fn provide_invalid_command_names() -> Vec<&'static str> {
    vec!["", "foo:"]
}

#[test]
fn testInvalidCommandNames() -> R {
    for name in provide_invalid_command_names() {
        let error = test_command()?.set_name(name).map(|_| ()).expect_err(name);
        assert!(error.is_invalid_argument());
        assert_eq!(
            format!("Command name \"{name}\" is invalid."),
            error.message()
        );
    }
    Ok(())
}

#[test]
fn testGetSetDescription() -> R {
    let mut command = test_command()?;
    assert_eq!(
        "description",
        command.get_description(),
        "->getDescription() returns the description"
    );
    let ret: *const Command = command.set_description("description1");
    assert!(
        std::ptr::eq(ret, &raw const command),
        "->setDescription() implements a fluent interface"
    );
    assert_eq!(
        "description1",
        command.get_description(),
        "->setDescription() sets the description"
    );
    Ok(())
}

#[test]
fn testGetSetHelp() -> R {
    let mut command = test_command()?;
    assert_eq!("help", command.get_help(), "->getHelp() returns the help");
    let ret: *const Command = command.set_help("help1");
    assert!(
        std::ptr::eq(ret, &raw const command),
        "->setHelp() implements a fluent interface"
    );
    assert_eq!("help1", command.get_help(), "->setHelp() sets the help");
    command.set_help("");
    assert_eq!(
        "",
        command.get_help(),
        "->getHelp() does not fall back to the description"
    );
    Ok(())
}

/// Upstream has no such test: `PHP_SELF` is the script that PHP runs.
#[test]
fn processed_help_names_the_program() -> R {
    let program = std::env::args().next().unwrap_or_default();
    let mut command = test_command()?;
    command.set_help("%command.full_name%");
    assert_eq!(
        format!("{program} namespace:name"),
        command.get_processed_help()
    );
    Ok(())
}

#[test]
fn testGetProcessedHelp() -> R {
    set_server("PHP_SELF", Some("bin/console"));

    let mut command = test_command()?;
    command.set_help("The %command.name% command does... Example: %command.full_name%.");
    assert!(
        command
            .get_processed_help()
            .contains("The namespace:name command does..."),
        "->getProcessedHelp() replaces %command.name% correctly"
    );
    assert!(
        !command.get_processed_help().contains("%command.full_name%"),
        "->getProcessedHelp() replaces %command.full_name%"
    );

    let mut command = test_command()?;
    command.set_help("");
    assert!(
        command.get_processed_help().contains("description"),
        "->getProcessedHelp() falls back to the description"
    );

    let mut command = test_command()?;
    command.set_help("The %command.name% command does... Example: %command.full_name%.");
    let mut application = Application::default();
    let command = application
        .add_command(command)?
        .expect("an enabled command is added");
    application.set_default_command("namespace:name", true)?;
    let help = command.lock().get_processed_help();
    assert!(
        help.contains("The namespace:name command does..."),
        "->getProcessedHelp() replaces %command.name% correctly in single command applications"
    );
    assert!(
        !help.contains("%command.full_name%"),
        "->getProcessedHelp() replaces %command.full_name% in single command applications"
    );
    Ok(())
}

/// This port's file in place of `__FILE__`.
const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
const LAUNCHER: &str = r#"["symfony","console"]"#;

const GLOBALS: [&str; 4] = [
    "PHP_SELF",
    "SCRIPT_FILENAME",
    "SYMFONY_CLI_CONSOLE_COMMAND",
    "SYMFONY_CLI_CONSOLE_SCRIPT",
];

/// `#[BackupGlobals(true)]`.
struct BackupGlobals([Option<String>; 4]);

impl Drop for BackupGlobals {
    fn drop(&mut self) {
        for (name, value) in GLOBALS.iter().zip(&self.0) {
            set_server(name, value.as_deref());
        }
    }
}

/// Sets `$_SERVER`'s `PHP_SELF`, `SCRIPT_FILENAME` and the launcher and
/// script of the Symfony CLI.
fn globals(
    php_self: &str,
    script: &str,
    launcher: Option<&str>,
    script_name: Option<&str>,
) -> BackupGlobals {
    let backup = BackupGlobals(GLOBALS.map(server));
    let values = [Some(php_self), Some(script), launcher, script_name];
    for (name, value) in GLOBALS.iter().zip(values) {
        set_server(name, value);
    }
    backup
}

/// `(new Command($name))->setHelp($help)`.
fn helping(name: &str, help: &str) -> Result<Command, ConsoleError> {
    let mut command = Command::new(Some(name), None)?;
    command.set_help(help);
    Ok(command)
}

#[rstest]
#[case(false)]
#[case(true)]
fn testProcessedHelpInvocation(#[case] single_command: bool) -> R {
    let _globals = globals("bin/console", FILE, Some(LAUNCHER), Some(FILE));

    let command = helping(
        "cache:clear",
        "%command.invocation%|%command.full_name%|php %command.full_name%",
    )?;
    let mut application = Application::default();
    let command = application.add_command(command)?.expect("a command");
    application.set_default_command("cache:clear", single_command)?;

    let suffix = if single_command { "" } else { " cache:clear" };
    assert_eq!(
        format!("symfony console{suffix}|bin/console{suffix}|php bin/console{suffix}"),
        command.lock().get_processed_help()
    );
    Ok(())
}

#[rstest]
#[case::no_metadata(None, None)]
#[case::invalid_json(Some("{"), Some(FILE))]
#[case::json_null(Some("null"), Some(FILE))]
#[case::json_scalar(Some(r#""symfony""#), Some(FILE))]
#[case::json_object(Some(r#"{"binary":"symfony","command":"console"}"#), Some(FILE))]
#[case::numeric_json_object(Some(r#"{"0":"symfony","1":"console"}"#), Some(FILE))]
#[case::empty_array(Some("[]"), Some(FILE))]
#[case::missing_subcommand(Some(r#"["symfony"]"#), Some(FILE))]
#[case::extra_argument(Some(r#"["symfony","console","cache:clear"]"#), Some(FILE))]
#[case::non_string_executable(Some(r#"[123,"console"]"#), Some(FILE))]
#[case::empty_executable(Some(r#"["","console"]"#), Some(FILE))]
#[case::non_console_launcher(Some(r#"["symfony","php"]"#), Some(FILE))]
#[case::nul_in_executable(Some(r#"["symfony\u0000","console"]"#), Some(FILE))]
#[case::different_script(
    Some(LAUNCHER),
    Some(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/main.rs"))
)]
#[case::missing_script(Some(LAUNCHER), None)]
#[case::nonexistent_script(
    Some(LAUNCHER),
    Some(concat!(env!("CARGO_MANIFEST_DIR"), "/missing-console"))
)]
#[case::nul_in_script(
    Some(LAUNCHER),
    Some(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml\0"))
)]
fn testProcessedHelpInvocationFallsBackToPhp(
    #[case] launcher: Option<&str>,
    #[case] script: Option<&str>,
) -> R {
    let _globals = globals(FILE, FILE, launcher, script);

    let command = helping("cache:clear", "%command.invocation%")?;

    // This port's program is not a script of PHP: it is named without one.
    let help = formatted(&command)?;
    assert!(
        help == format!("{FILE} cache:clear") || help == format!("php {FILE} cache:clear"),
        "{help}"
    );
    Ok(())
}

/// `(new OutputFormatter())->format($command->getProcessedHelp())`.
fn formatted(command: &Command) -> Result<String, ConsoleError> {
    let help = command.get_processed_help();
    OutputFormatter::default().format(Some(&help))
}

#[cfg(not(windows))]
#[test]
fn testProcessedHelpInvocationQuotesShellArgumentsAndFormatterTags() -> R {
    let launcher = r#"["/tmp/a user's <info>symfony","console"]"#;
    let _globals = globals(FILE, FILE, Some(launcher), Some(FILE));

    let command = helping("cache:clear", "<info>%command.invocation%</info>")?;

    assert_eq!(
        r"'/tmp/a user'\''s <info>symfony' console cache:clear",
        formatted(&command)?
    );
    Ok(())
}

/// There is no locale here: a path is quoted as it is.
#[cfg(not(windows))]
#[test]
fn testProcessedHelpInvocationPreservesNonAsciiPathsInTheCLocale() -> R {
    let launcher = r#"["\/tmp\/\u00e9t\u00e9\/symfony","console"]"#;
    let _globals = globals(FILE, FILE, Some(launcher), Some(FILE));

    let command = helping("cache:clear", "%command.invocation%")?;

    assert_eq!(
        "'/tmp/été/symfony' console cache:clear",
        command.get_processed_help()
    );
    Ok(())
}

#[cfg(not(windows))]
#[test]
fn testProcessedHelpInvocationQuotesTheScriptAndCommand() -> R {
    let _globals = globals("/tmp/a user's %command.name%/console", FILE, None, None);

    let command = helping("cache;clear", "%command.invocation%")?;

    let help = command.get_processed_help();
    assert!(
        help.ends_with(r"'/tmp/a user'\''s %command.name%/console' 'cache;clear'"),
        "{help}"
    );
    Ok(())
}

/// Windows quoting is only used on Windows.
#[cfg(windows)]
#[rstest]
#[case(r"C:\Program Files\Symfony\symfony.exe")]
#[case(r"C:\tools\100% !wow!\symfony.exe")]
fn testProcessedHelpInvocationPreservesWindowsPaths(#[case] launcher: &str) -> R {
    let command_line = format!(r#"["{}","console"]"#, launcher.replace('\\', r"\\"));
    let _globals = globals(FILE, FILE, Some(&command_line), Some(FILE));

    let command = helping("cache:clear", "%command.invocation%")?;

    assert_eq!(
        format!("\"{launcher}\" console cache:clear"),
        command.get_processed_help()
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn testProcessedHelpInvocationMatchesSymlinkedScripts() -> R {
    let link = std::env::temp_dir().join(format!("console-invocation-{}", std::process::id()));
    std::os::unix::fs::symlink(FILE, &link).expect("symlink");
    let script = link.to_string_lossy().into_owned();
    let _globals = globals(FILE, &script, Some(LAUNCHER), Some(FILE));

    let help =
        helping("cache:clear", "%command.invocation%").map(|command| command.get_processed_help());
    std::fs::remove_file(&link).expect("unlink");

    assert_eq!("symfony console cache:clear", help?);
    Ok(())
}

#[test]
fn testProcessedHelpInvocationInDescription() -> R {
    let _globals = globals(FILE, FILE, Some(LAUNCHER), Some(FILE));

    let mut command = Command::new(Some("cache:clear"), None)?;
    command.set_description("Run %command.invocation%.");

    assert_eq!(
        "Run symfony console cache:clear.",
        command.get_processed_help()
    );
    Ok(())
}

#[test]
fn testGetSetAliases() -> R {
    let mut command = test_command()?;
    let ret: *const Command = command.set_aliases(["name1"])?;
    assert!(
        std::ptr::eq(ret, &raw const command),
        "->setAliases() implements a fluent interface"
    );
    assert_eq!(
        &["name1".to_owned()],
        command.get_aliases(),
        "->setAliases() sets the aliases"
    );
    Ok(())
}

/// The anonymous class: aliases set before calling the parent constructor.
struct AliasesBeforeConstructor;

impl CommandHandler for AliasesBeforeConstructor {
    fn before_construct(&mut self, command: &mut Command) -> R {
        // set aliases before calling parent constructor
        command.set_aliases(["existingalias"])?;
        Ok(())
    }
}

#[test]
fn testAliasesSetBeforeParentConstructorArePreserved() -> R {
    let command = Command::with_handler(AliasesBeforeConstructor, Some("foo|newalias"))?;
    assert_eq!(
        &["existingalias".to_owned(), "newalias".to_owned()],
        command.get_aliases(),
        "Aliases set before parent::__construct() must be preserved."
    );
    Ok(())
}

#[test]
fn testSetAliasesAndHiddenViaName() -> R {
    for (name, expected_name, expected_aliases, expected_hidden) in [
        (
            "name|alias1|alias2",
            "name",
            vec!["alias1", "alias2"],
            false,
        ),
        ("|alias1|alias2", "alias1", vec!["alias2"], true),
    ] {
        let command = Command::new(Some(name), None)?;
        assert_eq!(Some(expected_name), command.get_name());
        assert_eq!(expected_hidden, command.is_hidden());
        assert_eq!(expected_aliases, command.get_aliases());
    }
    Ok(())
}

#[test]
fn testGetSynopsis() -> R {
    let mut command = test_command()?;
    command.add_option(
        "foo",
        Shortcut::None,
        None,
        "",
        Value::Null,
        SuggestedValues::None,
    )?;
    command.add_argument("bar", None, "", Value::Null, SuggestedValues::None)?;
    command.add_argument("info", None, "", Value::Null, SuggestedValues::None)?;
    assert_eq!(
        "namespace:name [--foo] [--] [<bar> [<info>]]",
        command.get_synopsis(false),
        "->getSynopsis() returns the synopsis"
    );
    Ok(())
}

#[test]
fn testAddGetUsages() -> R {
    let mut command = test_command()?;
    command.add_usage("foo1");
    command.add_usage("foo2");
    assert!(
        command
            .get_usages()
            .contains(&"namespace:name foo1".to_owned())
    );
    assert!(
        command
            .get_usages()
            .contains(&"namespace:name foo2".to_owned())
    );
    Ok(())
}

#[test]
fn testGetHelper() -> R {
    let application = Application::default();
    let mut command = test_command()?;
    command.set_application(Some(application.handle().clone()));
    let formatter_helper = FormatterHelper::new();
    assert_eq!(
        formatter_helper.get_name(),
        command.get_helper("formatter")?.get_name(),
        "->getHelper() returns the correct helper"
    );
    Ok(())
}

#[test]
fn testGetHelperWithoutHelperSet() -> R {
    let error = test_command()?
        .get_helper("formatter")
        .map(|_| ())
        .expect_err("LogicException");
    assert!(matches!(error, ConsoleError::Logic(_)));
    assert!(
        error.message().contains(
            "Cannot retrieve helper \"formatter\" because there is no HelperSet defined."
        )
    );
    Ok(())
}

#[test]
fn testMergeApplicationDefinition() -> R {
    let application1 = Application::default();
    application1.with_definition(|d| {
        d.add_arguments(vec![InputArgument::simple("foo", None, "")?])?;
        d.add_options(vec![InputOption::simple("bar", None, None, "")?])
    })?;
    let mut command = test_command()?;
    command.set_application(Some(application1.handle().clone()));
    command.set_definition(InputDefinition::new(vec![
        InputArgument::simple("bar", None, "")?.into(),
        InputOption::simple("foo", None, None, "")?.into(),
    ])?);

    command.merge_application_definition(true)?;
    let definition = command.get_definition();
    assert!(definition.has_argument("foo"));
    assert!(definition.has_argument("bar"));
    assert!(definition.has_option("foo"));
    assert!(definition.has_option("bar"));

    command.merge_application_definition(true)?;
    assert_eq!(
        3,
        command.get_definition().get_argument_count(),
        "->mergeApplicationDefinition() does not try to merge twice the application arguments and options"
    );
    Ok(())
}

#[test]
fn testMergeApplicationDefinitionWithoutArgsThenWithArgsAddsArgs() -> R {
    let application1 = Application::default();
    application1.with_definition(|d| {
        d.add_arguments(vec![InputArgument::simple("foo", None, "")?])?;
        d.add_options(vec![InputOption::simple("bar", None, None, "")?])
    })?;
    let mut command = test_command()?;
    command.set_application(Some(application1.handle().clone()));
    command.set_definition(InputDefinition::new(vec![])?);

    command.merge_application_definition(false)?;
    assert!(
        command.get_definition().has_option("bar"),
        "->mergeApplicationDefinition(false) merges the application and the command options"
    );
    assert!(
        !command.get_definition().has_argument("foo"),
        "->mergeApplicationDefinition(false) does not merge the application arguments"
    );

    command.merge_application_definition(true)?;
    assert!(
        command.get_definition().has_argument("foo"),
        "->mergeApplicationDefinition(true) merges the application arguments and the command arguments"
    );

    command.merge_application_definition(true)?;
    assert_eq!(
        2,
        command.get_definition().get_argument_count(),
        "->mergeApplicationDefinition() does not try to merge twice the application arguments"
    );
    Ok(())
}

#[test]
fn testRunInteractive() -> R {
    let mut tester = CommandTester::new(test_command()?);
    tester.execute(PhpArray::new(), interactive(true))?;
    assert_eq!(
        "interact called\nexecute called\n",
        tester.get_display(false)?,
        "->run() calls the interact() method if the input is interactive"
    );
    Ok(())
}

#[test]
fn testInvokableCommand() -> R {
    let command = Command::new(None, Some(invokable_test_command()))?;
    assert_eq!(Some("invokable:test"), command.get_name());
    assert_eq!(&["inv-test".to_owned()], command.get_aliases());
    assert_eq!(
        &[
            "invokable:test usage1".to_owned(),
            "invokable:test usage2".to_owned()
        ],
        command.get_usages()
    );
    assert_eq!("desc", command.get_description());
    assert_eq!("help me", command.get_help());

    let mut tester = CommandTester::from_code(invokable_test_command())?;
    assert_eq!(SUCCESS, tester.execute(PhpArray::new(), no_options())?);
    Ok(())
}

#[test]
fn testRunNonInteractive() -> R {
    let mut tester = CommandTester::new(test_command()?);
    tester.execute(PhpArray::new(), interactive(false))?;
    assert_eq!(
        "execute called\n",
        tester.get_display(false)?,
        "->run() does not call the interact() method if the input is not interactive"
    );
    Ok(())
}

#[test]
fn testExecuteMethodNeedsToBeOverridden() -> R {
    let error = Command::new(Some("foo"), None)?
        .run(&mut Input::string("")?, &mut NullOutput::new())
        .expect_err("LogicException");
    assert!(matches!(error, ConsoleError::Logic(_)));
    assert_eq!(
        "You must override the execute() method in the concrete command class.",
        error.message()
    );
    Ok(())
}

#[test]
fn testRunWithInvalidOption() -> R {
    let mut tester = CommandTester::new(test_command()?);
    let mut input = PhpArray::new();
    input.insert("--bar", Value::Bool(true));
    let error = tester
        .execute(input, no_options())
        .expect_err("InvalidOptionException");
    assert!(matches!(error, ConsoleError::InvalidOption(_)));
    assert_eq!("The \"--bar\" option does not exist.", error.message());
    Ok(())
}

#[test]
fn testIgnoreExtraArguments() -> R {
    let unparsed_tokens = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&unparsed_tokens);
    let mut command = Command::new(Some("docker"), None)?;
    command.set_ignore_extra_arguments(true);
    command.set_code(Code::closure(move |input, _| {
        *seen.lock().expect("lock") = input.get_unparsed_tokens();

        Ok(0)
    }));

    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);
    application.add_command(command)?;

    let status_code = application.run(
        &mut Input::argv(&["cli.php", "docker", "compose", "up", "--detach"], None)?,
        &mut NullOutput::new(),
    )?;

    assert_eq!(0, status_code);
    assert_eq!(
        ["compose", "up", "--detach"],
        **unparsed_tokens.lock().expect("lock")
    );
    Ok(())
}

#[test]
fn testRunWithApplication() -> R {
    let mut command = test_command()?;
    command.set_application(Some(Application::default().handle().clone()));
    let exit_code = command.run(&mut Input::string("")?, &mut NullOutput::new())?;
    assert_eq!(0, exit_code, "->run() returns an integer exit code");
    Ok(())
}

#[test]
fn testRunReturnsAlwaysInteger() -> R {
    let mut command = test_command()?;
    assert_eq!(
        0,
        command.run(&mut Input::string("")?, &mut NullOutput::new())?
    );
    Ok(())
}

#[test]
fn testRunWithProcessTitle() -> R {
    let mut command = test_command()?;
    command.set_application(Some(Application::default().handle().clone()));
    command.set_process_title("foo");
    assert_eq!(
        0,
        command.run(&mut Input::string("")?, &mut NullOutput::new())?
    );
    // cli_get_process_title(): the process is not renamed here; the
    // title is kept (crate README, Differences).
    assert_eq!(Some("foo"), command.get_process_title());
    Ok(())
}

/// `createCommandWithDeprecatedOption()`.
fn create_command_with_deprecated_option() -> Result<Command, ConsoleError> {
    let mut command = Command::new(Some("foo"), None)?;
    command.add_option(
        "deprecated",
        Shortcut::One("d"),
        Some(DEPRECATED),
        "A deprecated option",
        Value::Null,
        SuggestedValues::None,
    )?;
    command.set_code(Code::closure(|_, output| {
        output.writeln("done")?;

        Ok(0)
    }));
    Ok(command)
}

/// Executes the command with `capture_stderr_separately`.
fn execute_capturing(command: Command, input: PhpArray) -> Result<CommandTester, ConsoleError> {
    let mut tester = CommandTester::new(command);
    tester.set_capture_stderr_separately(true);
    tester.execute(input, no_options())?;
    Ok(tester)
}

#[test]
fn testDeprecatedOptionWritesAMessageOnStdErr() -> R {
    let mut tester = execute_capturing(
        create_command_with_deprecated_option()?,
        php_array!["--deprecated" => true],
    )?;

    let error_output = tester.get_error_output(false)?;
    assert!(
        error_output.contains("The option \"--deprecated|-d\" is deprecated."),
        "{error_output}"
    );
    assert_eq!("done\n", tester.get_display(false)?);
    Ok(())
}

#[test]
fn testDeprecatedOptionWritesAMessageWhenTheShortcutIsUsed() -> R {
    let tester = execute_capturing(
        create_command_with_deprecated_option()?,
        php_array!["-d" => true],
    )?;

    let error_output = tester.get_error_output(false)?;
    assert!(
        error_output.contains("The option \"--deprecated|-d\" is deprecated."),
        "{error_output}"
    );
    Ok(())
}

#[rstest]
#[case("--deprecated")]
#[case("--no-deprecated")]
#[case("-d")]
#[case("-D")]
fn testDeprecatedOptionWritesAMessageWhenTheNegationOrAnyShortcutIsUsed(#[case] name: &str) -> R {
    let mut command = Command::new(Some("foo"), None)?;
    command.add_option(
        "deprecated",
        Shortcut::One("d|D"),
        Some(VALUE_NEGATABLE | DEPRECATED),
        "A deprecated option",
        Value::Null,
        SuggestedValues::None,
    )?;
    command.set_code(Code::closure(|_, _| Ok(0)));

    let tester = execute_capturing(command, php_array![name => true])?;

    let error_output = tester.get_error_output(false)?;
    assert!(
        error_output.contains("The option \"--deprecated|--no-deprecated|-d|-D\" is deprecated."),
        "{error_output}"
    );
    Ok(())
}

#[test]
fn testDeprecatedOptionWritesNoMessageWhenNotUsed() -> R {
    let tester = execute_capturing(create_command_with_deprecated_option()?, PhpArray::new())?;

    assert_eq!("", tester.get_error_output(false)?);
    Ok(())
}

#[test]
fn testSetCode() -> R {
    let mut command = test_command()?;
    let ret: *const Command = command.set_code(Code::closure(|_, output| {
        output.writeln("from the code...")?;
        Ok(0)
    }));
    assert!(
        std::ptr::eq(ret, &raw const command),
        "->setCode() implements a fluent interface"
    );
    let mut tester = CommandTester::new(command);
    tester.execute(PhpArray::new(), no_options())?;
    assert_eq!(
        "interact called\nfrom the code...\n",
        tester.get_display(false)?
    );
    Ok(())
}

#[test]
fn testSetCodeWithNonClosureCallable() -> R {
    // $this->callableMethodCommand(...)
    let mut command = test_command()?;
    let ret: *const Command = command.set_code(Code::closure(|_, output| {
        output.writeln("from the code...")?;
        Ok(0)
    }));
    assert!(
        std::ptr::eq(ret, &raw const command),
        "->setCode() implements a fluent interface"
    );
    let mut tester = CommandTester::new(command);
    tester.execute(PhpArray::new(), no_options())?;
    assert_eq!(
        "interact called\nfrom the code...\n",
        tester.get_display(false)?
    );
    Ok(())
}

#[test]
fn testMethodCommandNameIsPrefixedWithTheClassLevelName() -> R {
    let command = Command::new(None, Some(method_based_test_command("cmd1", Some("cmd1"))))?;
    assert_eq!(Some("app:cmd0:cmd1"), command.get_name());

    let command = Command::new(None, Some(method_based_test_command("__invoke", None)))?;
    assert_eq!(Some("app:cmd0"), command.get_name());
    Ok(())
}

#[test]
fn testMethodCommandsOfAHiddenClassLevelNameAreHidden() -> R {
    // HiddenGroupCommands::one()
    let code = Code::from(Method {
        class: "Symfony\\Component\\Console\\Tests\\Command\\HiddenGroupCommands".to_owned(),
        method: "one".to_owned(),
        class_attribute: Some(AsCommand::with("hidden-group", None, &[], true, None, &[])),
        method_attribute: Some(AsCommand::new("one")),
        call: success(),
    });
    let command = Command::new(None, Some(code))?;
    assert_eq!(Some("hidden-group:one"), command.get_name());
    assert!(command.is_hidden());
    Ok(())
}

#[test]
fn testTheAttributeCannotBeOnBothTheClassAndItsInvokeMethod() {
    // AttributeOnBothCommand
    let code = Code::from(Method {
        class: "Symfony\\Component\\Console\\Tests\\Command\\AttributeOnBothCommand".to_owned(),
        method: "__invoke".to_owned(),
        class_attribute: Some(AsCommand::new("both")),
        method_attribute: Some(AsCommand::new("both-invoke")),
        call: success(),
    });
    let error = Command::new(None, Some(code)).expect_err("LogicException");
    assert!(matches!(error, ConsoleError::Logic(_)));
    assert_eq!(
        "The \"Symfony\\Component\\Console\\Tests\\Command\\AttributeOnBothCommand\" class and its \"__invoke()\" method cannot both have the \"Symfony\\Component\\Console\\Attribute\\AsCommand\" attribute.",
        error.message()
    );
}

#[test]
fn testMethodCommandNameMustNotRepeatTheClassLevelName() {
    // RepeatedPrefixCommands::one()
    let code = Code::from(Method {
        class: "Symfony\\Component\\Console\\Tests\\Command\\RepeatedPrefixCommands".to_owned(),
        method: "one".to_owned(),
        class_attribute: Some(AsCommand::new("group")),
        method_attribute: Some(AsCommand::new("group:one")),
        call: success(),
    });
    let error = Command::new(None, Some(code)).expect_err("LogicException");
    assert!(matches!(error, ConsoleError::Logic(_)));
    assert_eq!(
        "The name \"group:one\" of the command \"Symfony\\Component\\Console\\Tests\\Command\\RepeatedPrefixCommands::one()\" repeats the class-level name \"group\": method-level names are relative to it, use \"one\" instead.",
        error.message()
    );
}

/// `Php8Command`.
struct Php8Command;

impl CommandHandler for Php8Command {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\Command\\Php8Command"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "foo",
            Some("desc"),
            &["f"],
            true,
            Some("help"),
            &["usage1", "usage2"],
        ))
    }
}

#[test]
fn testCommandAttribute() -> R {
    let command = Command::with_handler(Php8Command, None)?;
    assert_eq!(Some("foo"), command.get_name());
    assert_eq!("desc", command.get_description());
    assert_eq!("help", command.get_help());
    assert_eq!(2, command.get_usages().len());
    assert!(command.get_usages()[0].contains("usage1"));
    assert!(command.is_hidden());
    assert_eq!(&["f".to_owned()], command.get_aliases());
    // Standard commands don't have code.
    assert!(command.get_code().is_none());
    Ok(())
}

/// A command class with this attribute, and with `configure()`.
struct Attributed {
    attribute: AsCommand,
    configure: fn(&mut Command) -> R,
    invoke: Option<Function>,
}

impl CommandHandler for Attributed {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Command\\Command@anonymous"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(self.attribute.clone())
    }

    fn configure(&mut self, command: &mut Command) -> R {
        (self.configure)(command)
    }

    fn invoke(&self) -> Option<Function> {
        self.invoke.clone()
    }
}

fn attributed(
    attribute: AsCommand,
    configure: fn(&mut Command) -> R,
) -> Result<Command, ConsoleError> {
    let handler = Attributed {
        attribute,
        configure,
        invoke: None,
    };
    Command::with_handler(handler, None)
}

/// `Php8CommandWithCallables`: the attribute has the callables' results,
/// which the converter writes.
#[test]
fn testCommandAttributeWithCallables() -> R {
    let generate_description = || "Generated description";
    let generate_help = || "Generated help";
    let attribute = AsCommand::with(
        "foo3",
        Some(generate_description()),
        &[],
        false,
        Some(generate_help()),
        &[],
    );
    let command = attributed(attribute, |_| Ok(()))?;

    assert_eq!("Generated description", command.get_description());
    assert_eq!("Generated help", command.get_help());
    Ok(())
}

#[test]
fn testCommandAttributeDescriptionIsNeverResolvedAsCallable() -> R {
    // "define" is the name of a PHP function, it must still be taken as a plain description
    let attribute = AsCommand::with("foo", Some("define"), &[], false, Some("define"), &[]);
    let command = attributed(attribute, |_| Ok(()))?;

    assert_eq!("define", command.get_description());
    assert_eq!("define", command.get_help());
    Ok(())
}

/// `new InputOption('flag', $shortcut, $mode, $description)`.
fn flag(
    shortcut: Option<&str>,
    mode: Option<i64>,
    description: &str,
) -> Result<InputOption, ConsoleError> {
    InputOption::simple("flag", shortcut, mode, description)
}

/// `#[AsCommand(name: 'foo', options: [$option])]`.
fn foo_with(option: InputOption) -> AsCommand {
    AsCommand::new("foo").with_options(vec![option])
}

/// `#[Argument] string $name = ''`.
fn name_parameter() -> Parameter {
    Parameter::new("name")
        .typed("string")
        .optional("")
        .with(Argument::default())
}

fn method(name: &str, parameters: Vec<Parameter>) -> Function {
    Function::method("class@anonymous", name, parameters, |_| Ok(Value::Int(0)))
}

fn argument_names(definition: &InputDefinition) -> Vec<&str> {
    definition
        .get_arguments()
        .iter()
        .map(InputArgument::get_name)
        .collect()
}

fn option_names(definition: &InputDefinition) -> Vec<&str> {
    definition
        .get_options()
        .iter()
        .map(InputOption::get_name)
        .collect()
}

#[test]
fn testAttributeListedOptionsComeAfterTheParameters() -> R {
    let dry_run = Parameter::new("dryRun")
        .typed("bool")
        .optional(false)
        .with(OptionAttribute::default());
    let mut invokable = method("__invoke", vec![name_parameter(), dry_run]);
    invokable.class_attribute = Some(foo_with(flag(Some("f"), Some(VALUE_NONE), "Flag")?));

    let command = Command::new(None, Some(Code::from(invokable)))?;
    let definition = command.try_get_definition()?;

    assert_eq!(["name"], *argument_names(definition));
    assert_eq!(["dry-run", "flag"], *option_names(definition));
    let flag = definition.get_option("flag")?;
    assert_eq!(Some("f"), flag.get_shortcut());
    assert_eq!("Flag", flag.get_description());
    Ok(())
}

#[test]
fn testAttributeListedOptionsOnAMethodCommand() -> R {
    let mut run = method("run", vec![name_parameter()]);
    run.method_attribute = Some(foo_with(flag(None, None, "")?));

    let command = Command::new(None, Some(Code::from(run)))?;
    let definition = command.try_get_definition()?;

    assert_eq!(["name"], *argument_names(definition));
    assert_eq!(["flag"], *option_names(definition));
    Ok(())
}

#[test]
fn testAttributeListedOptionsOnACommandSubclass() -> R {
    let command = attributed(foo_with(flag(None, None, "")?), |command| {
        command.add_option(
            "configured",
            Shortcut::None,
            None,
            "",
            Value::Null,
            SuggestedValues::None,
        )?;
        Ok(())
    })?;

    assert_eq!(
        ["configured", "flag"],
        *option_names(command.try_get_definition()?)
    );
    Ok(())
}

#[test]
fn testAttributeListedOptionsSurviveASetDefinitionCall() -> R {
    let command = attributed(foo_with(flag(None, None, "")?), |command| {
        command.set_definition_items(vec![InputArgument::simple("arg", None, "")?.into()])?;
        Ok(())
    })?;

    assert_eq!(["arg"], *argument_names(command.try_get_definition()?));
    assert_eq!(["flag"], *option_names(command.get_native_definition()));
    Ok(())
}

#[test]
fn testAttributeListedOptionsOnAnInvokableCommandSubclass() -> R {
    let handler = Attributed {
        attribute: foo_with(flag(None, None, "")?),
        configure: |_| Ok(()),
        invoke: Some(method("__invoke", vec![name_parameter()])),
    };
    let command = Command::with_handler(handler, None)?;
    let definition = command.try_get_definition()?;

    assert_eq!(["name"], *argument_names(definition));
    assert_eq!(["flag"], *option_names(definition));
    Ok(())
}

#[test]
fn testAttributeListedOptionMustNotRepeatAParameter() -> R {
    let parameter = Parameter::new("flag")
        .typed("bool")
        .optional(false)
        .with(OptionAttribute::default());
    let mut invokable = method("__invoke", vec![parameter]);
    invokable.class_attribute = Some(foo_with(flag(None, Some(VALUE_REQUIRED), "")?));

    let error = Command::new(None, Some(Code::from(invokable)))
        .and_then(|command| command.try_get_definition().cloned())
        .expect_err("a LogicException");
    assert!(matches!(error, ConsoleError::Logic(_)), "{error:?}");
    assert_eq!("An option named \"flag\" already exists.", error.message());
    Ok(())
}

#[test]
fn testDefaultCommand() -> R {
    let mut apl = Application::default();
    apl.set_default_command("foo", false)?;
    assert_eq!("foo", apl.default_command());

    apl.set_default_command("foo2", false)?;
    assert_eq!("foo2", apl.default_command());
    Ok(())
}

#[test]
fn testSynopsisReflectsChangesToNameAndDefinition() -> Result<(), ConsoleError> {
    let mut command = Command::new(Some("app:old"), None)?;
    assert_eq!("app:old", command.get_synopsis(false));
    assert_eq!("app:old", command.get_synopsis(true));

    command.set_name("app:new")?;
    assert_eq!("app:new", command.get_synopsis(false));

    let mut definition = command.get_definition().clone();
    definition.add_option(InputOption::simple("dry-run", None, None, "")?)?;
    command.set_definition(definition);
    assert_eq!("app:new [--dry-run]", command.get_synopsis(false));
    assert_eq!("app:new [options]", command.get_synopsis(true));

    command.set_definition(InputDefinition::new(vec![
        InputArgument::simple("user", Some(REQUIRED), "")?.into(),
    ])?);
    assert_eq!("app:new <user>", command.get_synopsis(false));
    Ok(())
}
