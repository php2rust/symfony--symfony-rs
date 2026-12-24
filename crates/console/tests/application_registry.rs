//! `ApplicationTest`'s tests of the command registry with disabled lazy
//! commands, aliases, ambiguous names, and subclasses that change the
//! defaults, with upstream's names and assertions. A PHP subclass is an
//! [`ApplicationSubclass`]; PHPUnit's mock of `getNamespaces()` is one
//! too.
//!
//! Upstream: symfony/console Tests/ApplicationTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::any::Any;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::{Application, ApplicationSubclass, SharedCommand};
use php2rs_rustfony_console::attribute::as_command::AsCommand;
use php2rs_rustfony_console::command::command::{Code, Command, CommandHandler, SUCCESS};
use php2rs_rustfony_console::command::invokable_command::Function;
use php2rs_rustfony_console::command_loader::factory_command_loader::{
    CommandFactory, FactoryCommandLoader,
};
use php2rs_rustfony_console::helper::formatter_helper::FormatterHelper;
use php2rs_rustfony_console::helper::helper_set::HelperSet;
use php2rs_rustfony_console::input::input_definition::InputDefinition;
use php2rs_rustfony_console::input::input_option::{InputOption, VALUE_NONE};
use php2rs_rustfony_console::tester::application_tester::{ApplicationTester, RunOptions};

type R = Result<(), ConsoleError>;

/// `FooCommand` (Tests/Fixtures/FooCommand.php).
struct FooCommand;

impl CommandHandler for FooCommand {
    fn class(&self) -> &'static str {
        "FooCommand"
    }

    fn configure(&mut self, command: &mut Command) -> R {
        command.set_name("foo:bar")?;
        command.set_description("The foo:bar command");
        command.set_aliases(["afoobar"])?;
        Ok(())
    }
}

/// `DisabledCommand` (ApplicationTest.php): `isEnabled()` is false.
struct DisabledCommand;

impl CommandHandler for DisabledCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\DisabledCommand"
    }

    fn is_enabled(&self, _command: &Command) -> bool {
        false
    }
}

/// `InvokableExtendingCommandTestCommand`
/// (Tests/Fixtures/InvokableExtendingCommandTestCommand.php).
struct InvokableExtendingCommandTestCommand;

impl CommandHandler for InvokableExtendingCommandTestCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\Fixtures\\InvokableExtendingCommandTestCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::new("invokable:test"))
    }

    fn invoke(&self) -> Option<Function> {
        Some(Function::method(
            self.class(),
            "__invoke",
            Vec::new(),
            |_| Ok(Value::Int(SUCCESS)),
        ))
    }
}

/// `FactoryCommandLoader(['disabled' => static fn () => new DisabledCommand()])`.
fn disabled_loader() -> Arc<FactoryCommandLoader> {
    let factory: CommandFactory = Arc::new(|| {
        Ok(SharedCommand::new(Command::with_handler(
            DisabledCommand,
            None,
        )?))
    });
    Arc::new(FactoryCommandLoader::new(vec![(
        "disabled".to_owned(),
        factory,
    )]))
}

#[test]
fn testAddCommandWithInvokableExtendedCommand() -> R {
    let mut application = Application::default();
    let foo = SharedCommand::new(Command::with_handler(
        InvokableExtendingCommandTestCommand,
        None,
    )?);
    application.add_command(foo.clone())?;
    let commands = application.all(None)?;

    let command = &commands
        .iter()
        .find(|(name, _)| name == "invokable:test")
        .expect("invokable:test")
        .1;
    assert!(foo.ptr_eq(command));
    Ok(())
}

#[test]
fn testAllExcludesDisabledLazyCommand() -> R {
    let mut application = Application::default();
    application.set_command_loader(disabled_loader());
    assert!(
        !application
            .all(None)?
            .iter()
            .any(|(name, _)| name == "disabled")
    );
    Ok(())
}

#[test]
fn testGetDisabledLazyCommand() {
    let mut application = Application::default();
    application.set_command_loader(disabled_loader());

    let error = application.get("disabled").expect_err("an exception");
    std::assert_matches!(error, ConsoleError::CommandNotFound(..));
}

#[test]
fn testHasReturnsFalseForDisabledLazyCommand() -> R {
    let mut application = Application::default();
    application.set_command_loader(disabled_loader());
    assert!(!application.has("disabled")?);
    Ok(())
}

#[test]
fn testFindAlternativeCommandsWithAnAlias() -> R {
    let foo_command = SharedCommand::new(Command::with_handler(FooCommand, None)?);
    foo_command.lock().set_aliases(["foo2"])?;

    let mut application = Application::default();
    let loaded = foo_command.clone();
    let factory: CommandFactory = Arc::new(move || Ok(loaded.clone()));
    application.set_command_loader(Arc::new(FactoryCommandLoader::new(vec![(
        "foo3".to_owned(),
        factory,
    )])));
    application.add_command(foo_command.clone())?;

    let result = application.find("foo")?;

    assert!(foo_command.ptr_eq(&result));
    Ok(())
}

/// The mock: `getNamespaces()` is expected once and returns `namespaces`.
struct NamespacesMock {
    namespaces: &'static [&'static str],
    calls: AtomicUsize,
}

impl ApplicationSubclass for NamespacesMock {
    fn get_namespaces(&self, _application: &mut Application) -> Result<Vec<String>, ConsoleError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.namespaces.iter().map(|&n| n.to_owned()).collect())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn testFindNamespaceDoesNotFailOnDeepSimilarNamespaces() -> R {
    let mock = Arc::new(NamespacesMock {
        namespaces: &["foo:sublong", "bar:sub"],
        calls: AtomicUsize::new(0),
    });
    let mut application = Application::default();
    application.set_subclass(mock.clone());

    assert_eq!("foo:sublong", application.find_namespace("f:sub")?);
    assert_eq!(1, mock.calls.load(Ordering::SeqCst));
    Ok(())
}

#[test]
fn testRegisterAmbiguous() -> R {
    let code = || {
        Code::closure(|_, output| {
            output.writeln("It works!")?;
            Ok(0)
        })
    };

    let mut application = Application::default();
    application.set_auto_exit(false);
    let test_foo = application.register("test-foo")?.expect("registered");
    test_foo.lock().set_aliases(["test"])?;
    test_foo.lock().set_code(code());

    let test_bar = application.register("test-bar")?.expect("registered");
    test_bar.lock().set_code(code());

    let mut tester = ApplicationTester::new(application);
    let mut input = PhpArray::new();
    input.push(Value::from("test")).expect("push");
    let _exit_code = tester.run(input, RunOptions::default())?;
    assert!(tester.get_display(true)?.contains("It works!"));
    Ok(())
}

/// `CustomApplication` (ApplicationTest.php): its own default input
/// definition and helper set.
struct CustomApplication;

impl ApplicationSubclass for CustomApplication {
    fn get_default_input_definition(
        &self,
        _default_command: &str,
    ) -> Result<InputDefinition, ConsoleError> {
        InputDefinition::new(vec![
            InputOption::simple(
                "--custom",
                Some("-c"),
                Some(VALUE_NONE),
                "Set the custom input definition.",
            )?
            .into(),
        ])
    }

    fn get_default_helper_set(&self) -> Arc<HelperSet> {
        Arc::new(HelperSet::new(vec![(None, Arc::new(FormatterHelper))]))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn custom_application() -> Application {
    let mut application = Application::default();
    application.set_subclass(Arc::new(CustomApplication));
    application
}

#[test]
fn testOverwritingDefaultHelperSetOverwritesDefaultValues() {
    let mut application = custom_application();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);

    application.set_helper_set(Arc::new(HelperSet::new(vec![(
        None,
        Arc::new(FormatterHelper),
    )])));

    let helper_set = application.get_helper_set();

    assert!(helper_set.has("formatter"));

    // no other default helper set should be returned
    assert!(!helper_set.has("dialog"));
    assert!(!helper_set.has("progress"));
}

#[test]
fn testOverwritingDefaultInputDefinitionOverwritesDefaultValues() -> R {
    let mut application = custom_application();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);

    let input_definition = application.get_definition()?;

    // check whether the default arguments and options are not returned any more
    assert!(!input_definition.has_argument("command"));

    assert!(!input_definition.has_option("help"));
    assert!(!input_definition.has_option("quiet"));
    assert!(!input_definition.has_option("verbose"));
    assert!(!input_definition.has_option("version"));
    assert!(!input_definition.has_option("ansi"));
    assert!(!input_definition.has_negation("no-ansi"));
    assert!(!input_definition.has_option("no-interaction"));

    assert!(input_definition.has_option("custom"));
    Ok(())
}

/// A command that holds something, to see when it is freed.
struct HoldingCommand(#[expect(dead_code, reason = "held until freed")] Arc<()>);

impl CommandHandler for HoldingCommand {
    fn class(&self) -> &'static str {
        "HoldingCommand"
    }

    fn configure(&mut self, command: &mut Command) -> R {
        command.set_name("holding")?;
        command.set_aliases(["alias"])?;
        Ok(())
    }
}

/// The application and its commands hold each other: PHP's cycle
/// collector frees them (the port's own test).
#[test]
fn a_dropped_application_frees_its_commands() -> R {
    let held = Arc::new(());
    let mut application = Application::default();
    application.add_command(Command::with_handler(
        HoldingCommand(Arc::clone(&held)),
        None,
    )?)?;
    application.find("alias")?;

    drop(application);

    assert_eq!(1, Arc::strong_count(&held));
    Ok(())
}

/// A command that is still held keeps its application and the other
/// commands (the port's own test).
#[test]
fn a_held_command_keeps_its_application() -> R {
    let mut application = Application::default();
    application.add_command(Command::with_handler(FooCommand, None)?)?;
    let command = application.find("foo:bar")?;

    drop(application);

    let handle = command.lock().get_application().cloned();
    let mut application = handle.expect("an application").application();
    assert!(application.has("help")?);
    assert!(application.has("foo:bar")?);
    Ok(())
}

/// The last command held outside, as a container holds its services,
/// frees its application and the other commands (the port's own test).
#[test]
fn the_last_held_command_frees_its_application() -> R {
    let held = Arc::new(());
    let mut application = Application::default();
    application.add_command(Command::with_handler(
        HoldingCommand(Arc::clone(&held)),
        None,
    )?)?;
    application.add_command(Command::with_handler(FooCommand, None)?)?;
    let services = [application.find("foo:bar")?, application.find("help")?];
    let [first, last] = services.map(|command| command.to_value());

    drop(application);
    drop(first);
    assert_eq!(2, Arc::strong_count(&held));

    drop(last);
    assert_eq!(1, Arc::strong_count(&held));
    Ok(())
}

/// The real command of a lazy command, held by a container, keeps the
/// application until it is dropped (the port's own test).
#[test]
fn a_held_real_command_keeps_its_application() -> R {
    let held = Arc::new(());
    let real = SharedCommand::new(Command::with_handler(
        HoldingCommand(Arc::clone(&held)),
        None,
    )?);
    let factory = Mutex::new(Some(real.clone()));
    let mut application = Application::default();
    application.add_command(SharedCommand::lazy(
        "holding",
        &[],
        "",
        false,
        Arc::new(move || Ok(factory.lock().unwrap().take().expect("made once"))),
        None,
    )?)?;
    application.find("holding")?.get_command()?;

    drop(application);
    let handle = real.lock().get_application().cloned();
    assert!(handle.expect("an application").application().has("help")?);

    drop(real);
    assert_eq!(1, Arc::strong_count(&held));
    Ok(())
}

/// An application still held when its last command is dropped keeps its
/// commands, with their helper sets (the port's own test).
#[test]
fn a_held_application_keeps_its_commands() -> R {
    let mut application = Application::default();
    application.add_command(Command::with_handler(FooCommand, None)?)?;
    let command = application.find("foo:bar")?;
    drop(application);
    let mut application = command
        .lock()
        .get_application()
        .expect("an application")
        .application();

    drop(command);

    let command = application.find("foo:bar")?;
    let command = command.lock();
    assert!(command.get_application().is_some());
    assert!(command.get_helper_set().is_some());
    Ok(())
}

struct OwnHelp;

impl ApplicationSubclass for OwnHelp {
    fn get_help(&self, application: &Application) -> String {
        format!("Own title\n{}", application.parent_get_help())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `list` shows the text of a subclass's `getHelp()`.
#[test]
fn help_of_a_subclass() -> R {
    let mut application = Application::new("foo", "1.0");
    application.set_subclass(Arc::new(OwnHelp));
    application.set_auto_exit(false);
    let mut tester = ApplicationTester::new(application);
    tester.run(
        PhpArray::from_iter([("command", Value::from("list"))]),
        RunOptions::default(),
    )?;
    let display = tester.get_display(true)?;
    assert!(
        display.starts_with("Own title\nfoo 1.0\n\nUsage:\n"),
        "{display}"
    );
    Ok(())
}
