//! `ApplicationCommandTreeTest`, with upstream's names and assertions.
//!
//! `$this->runs` is a [`Runs`]: the input each command ran with. The
//! anonymous `BufferedOutput&ConsoleOutputInterface` of upstream is a
//! [`TestOutput`], which keeps the output and the error output apart.
//!
//! Upstream: symfony/console Tests/ApplicationCommandTreeTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::{Application, ApplicationHandle, SharedCommand};
use php2rs_rustfony_console::attribute::reflection::reflection_member::Parameter;
use php2rs_rustfony_console::command::command::{Code, Command};
use php2rs_rustfony_console::command::default_commands::{COMPLETION_API_VERSION, HelpCommand};
use php2rs_rustfony_console::command::invokable_command::{Arg, Function};
use php2rs_rustfony_console::command_chain::CommandChain;
use php2rs_rustfony_console::command_loader::factory_command_loader::{
    CommandFactory, FactoryCommandLoader,
};
use php2rs_rustfony_console::event::console_command_event::ConsoleCommandEvent;
use php2rs_rustfony_console::event::console_error_event::ConsoleErrorEvent;
use php2rs_rustfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::OPTIONAL;
use php2rs_rustfony_console::input::input_option::{
    InputOption, Shortcut, VALUE_NONE, VALUE_REQUIRED,
};
use php2rs_rustfony_console::output::null_output::NullOutput;
use php2rs_rustfony_console::output::output::{BufferedOutput, VERBOSITY_NORMAL};
use php2rs_rustfony_console::output::test_output::TestOutput;
use php2rs_rustfony_console::tester::application_tester::{ApplicationTester, RunOptions};
use php2rs_rustfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use rstest::rstest;
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface as _, EventObject, Listener,
};

type R = Result<(), ConsoleError>;

/// `$this->runs`.
#[derive(Clone, Default)]
struct Runs(Arc<Mutex<BTreeMap<String, Input>>>);

impl Runs {
    fn has(&self, name: &str) -> bool {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(name)
    }

    fn input(&self, name: &str) -> Input {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(name)
            .cloned()
            .unwrap_or_else(|| panic!("\"{name}\" did not run"))
    }

    fn argument(&self, name: &str, argument: &str) -> Value {
        self.input(name).get_argument(argument).expect("argument")
    }

    fn option(&self, name: &str, option: &str) -> Value {
        self.input(name).get_option(option).expect("option")
    }

    /// `function (InputInterface $input) { $this->runs[$name] = $input;
    /// return 0; }`.
    fn code(&self, name: &str) -> Code {
        let runs = Arc::clone(&self.0);
        let name = name.to_owned();
        Code::closure(move |input, _| {
            runs.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(name.clone(), input.clone());

            Ok(0)
        })
    }

    /// `(new Command($name))->setCode($this->code)`.
    fn command(&self, name: &str) -> Command {
        let mut command = plain(name);
        command.set_code(self.code(name));
        command
    }
}

fn application() -> Application {
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);
    application
}

fn plain(name: &str) -> Command {
    Command::new(Some(name), None).expect("command")
}

fn argument(command: &mut Command, name: &str, values: &[&str]) -> R {
    command.add_argument(
        name,
        Some(OPTIONAL),
        "",
        Value::Null,
        SuggestedValues::list(values.iter().copied()),
    )?;
    Ok(())
}

fn option(command: &mut Command, name: &str, shortcut: Shortcut<'_>, mode: i64) -> R {
    command.add_option(
        name,
        shortcut,
        Some(mode),
        "",
        Value::Null,
        SuggestedValues::None,
    )?;
    Ok(())
}

/// `createTreeApplication()`.
fn create_tree_application() -> Result<(Application, Runs), ConsoleError> {
    let runs = Runs::default();
    let mut application = application();

    let mut docker = plain("docker");
    option(&mut docker, "context", Shortcut::One("c"), VALUE_REQUIRED)?;

    let mut compose = plain("docker:compose");
    option(&mut compose, "file", Shortcut::One("f"), VALUE_REQUIRED)?;
    argument(&mut compose, "project", &["api", "web"])?;

    let mut up = runs.command("docker:compose:up");
    argument(&mut up, "service", &["web", "db"])?;
    option(&mut up, "detach", Shortcut::One("d"), VALUE_NONE)?;

    let mut deploy = runs.command("deploy");
    argument(&mut deploy, "target", &["prod", "staging"])?;

    let mut leaf_b = runs.command("tree:a:b");
    option(&mut leaf_b, "fast", Shortcut::None, VALUE_NONE)?;

    for command in [
        docker,
        compose,
        up,
        deploy,
        runs.command("deploy:rollback"),
        plain("tree"),
        leaf_b,
    ] {
        application.add_command(command)?;
    }

    let mut ns_leaf = runs.command("ns:sub");
    ns_leaf.set_description("A leaf without a registered root");
    option(&mut ns_leaf, "fast", Shortcut::None, VALUE_NONE)?;
    application.add_command(ns_leaf)?;

    Ok((application, runs))
}

/// `new ArgvInput(['cli.php', ...$tokens])`.
fn argv(tokens: &[&str]) -> Input {
    let mut argv = vec!["cli.php"];
    argv.extend(tokens);
    Input::argv(&argv, None).expect("input")
}

/// `$application->run(new ArgvInput([...]), new NullOutput())`.
fn run(application: &mut Application, tokens: &[&str]) -> Result<i64, ConsoleError> {
    application.run(&mut argv(tokens), &mut NullOutput::default())
}

/// The exit code and what a `BufferedOutput` gets.
fn display(application: &mut Application, tokens: &[&str]) -> Result<(i64, String), ConsoleError> {
    let mut output = BufferedOutput::new(None, false, None);
    let exit_code = application.run(&mut argv(tokens), &mut output)?;
    Ok((exit_code, output.fetch()))
}

/// The exit code, the output and the error output.
fn console_display(
    application: &mut Application,
    tokens: &[&str],
) -> Result<(i64, String, String), ConsoleError> {
    let mut output = TestOutput::new(false, VERBOSITY_NORMAL, None);
    let exit_code = application.run(&mut argv(tokens), &mut output)?;
    Ok((
        exit_code,
        output.get_output_contents(),
        output.get_error_output_contents(),
    ))
}

fn names(chain: &CommandChain) -> Vec<String> {
    chain
        .get_commands()
        .iter()
        .filter_map(SharedCommand::name)
        .collect()
}

/// What a command's code saw, for the test.
type Observed<T> = Arc<Mutex<T>>;

fn get<T: Clone>(observed: &Observed<T>) -> T {
    observed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn set<T>(observed: &Observed<T>, value: T) {
    *observed.lock().unwrap_or_else(PoisonError::into_inner) = value;
}

/// `static function (CommandChain $chain) { $f($chain); return 0; }`.
fn chain_code(f: impl Fn(&CommandChain) + Send + Sync + 'static) -> Code {
    Code::from(Function::closure(
        vec![Parameter::new("chain").typed(CommandChain::CLASS)],
        move |invocation| {
            let Some(Arg::CommandChain(chain)) = invocation.arguments.first() else {
                panic!("a CommandChain");
            };
            f(chain);

            Ok(Value::Int(0))
        },
    ))
}

fn set_code(application: &mut Application, name: &str, code: Code) -> R {
    application.get(name)?.lock().set_code(code);
    Ok(())
}

#[test]
fn testSpacedInvocationRunsTheLeaf() -> R {
    let (mut application, runs) = create_tree_application()?;

    let exit_code = run(
        &mut application,
        &["docker", "compose", "up", "web", "--detach"],
    )?;

    assert_eq!(0, exit_code);
    assert_eq!(
        Value::from("web"),
        runs.argument("docker:compose:up", "service")
    );
    assert_eq!(
        Value::Bool(true),
        runs.option("docker:compose:up", "detach")
    );
    Ok(())
}

#[test]
fn testEachLevelParsesItsOwnOptions() -> R {
    let (mut application, runs) = create_tree_application()?;

    let exit_code = run(
        &mut application,
        &[
            "docker",
            "--context=prod",
            "compose",
            "-f",
            "app.yaml",
            "up",
            "web",
        ],
    )?;

    assert_eq!(0, exit_code);
    assert_eq!(
        Value::from("web"),
        runs.argument("docker:compose:up", "service")
    );
    assert!(!runs.input("docker:compose:up").has_option("file"));
    Ok(())
}

#[test]
fn testApplicationOptionsBoundAtAnAncestorLevelReachTheLeaf() -> R {
    let (mut application, runs) = create_tree_application()?;
    application.with_definition(|definition| {
        definition.add_option(InputOption::new(
            "stage",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            "",
            Value::Null,
            SuggestedValues::None,
        )?)
    })?;

    run(
        &mut application,
        &["docker", "-v", "--stage=blue", "compose", "--no-ansi", "up"],
    )?;

    let input = runs.input("docker:compose:up");
    assert_eq!(Value::Bool(true), input.get_option("verbose")?);
    assert_eq!(Value::from("blue"), input.get_option("stage")?);
    assert_eq!(Value::Bool(false), input.get_option("ansi")?);
    assert!(input.has_parameter_option(&["--stage"], false));
    let text = input.to_php_string();
    assert!(text.contains("-v --stage=blue --no-ansi"), "{text}");
    Ok(())
}

#[test]
fn testARepeatedShortcutIsReplayedAsGiven() -> R {
    let (mut application, runs) = create_tree_application()?;

    run(&mut application, &["docker", "-vv", "compose", "up"])?;

    let input = runs.input("docker:compose:up");
    assert!(input.has_parameter_option(&["-vv"], false));
    assert!(input.to_php_string().contains("-vv"));
    Ok(())
}

#[test]
fn testUnknownOptionBeforeABranchFailsOnThatLevel() -> R {
    let (mut application, _) = create_tree_application()?;

    let error = run(&mut application, &["docker", "--nope", "compose", "up"]).unwrap_err();
    assert!(matches!(error, ConsoleError::Runtime(_)), "{error:?}");
    assert_eq!("The \"--nope\" option does not exist.", error.message());
    Ok(())
}

#[test]
fn testLeafKeepsStrictParsing() -> R {
    let (mut application, _) = create_tree_application()?;

    let error = run(
        &mut application,
        &["docker", "compose", "up", "web", "extra"],
    )
    .unwrap_err();
    // it extends RuntimeException
    assert!(
        matches!(error, ConsoleError::UnexpectedArgument(_)),
        "{error:?}"
    );
    assert!(error.message().contains("Too many arguments"));
    Ok(())
}

#[test]
fn testSubCommandsBindBeforeArgumentSlots() -> R {
    let (mut application, runs) = create_tree_application()?;

    assert_eq!(0, run(&mut application, &["deploy", "rollback"])?);
    assert!(runs.has("deploy:rollback"));
    assert!(!runs.has("deploy"));
    Ok(())
}

#[test]
fn testDoubleDashBindsArgumentsToTheCurrentNode() -> R {
    let (mut application, runs) = create_tree_application()?;

    assert_eq!(0, run(&mut application, &["deploy", "--", "rollback"])?);
    assert_eq!(Value::from("rollback"), runs.argument("deploy", "target"));
    assert!(!runs.has("deploy:rollback"));
    Ok(())
}

#[test]
fn testNodeWithCodeStillRunsWhenNoSubCommandIsGiven() -> R {
    let (mut application, runs) = create_tree_application()?;

    assert_eq!(0, run(&mut application, &["deploy"])?);
    assert_eq!(Value::Null, runs.argument("deploy", "target"));
    Ok(())
}

#[test]
fn testATokenNamingNoSubCommandIsTheNodeArgument() -> R {
    let (mut application, runs) = create_tree_application()?;

    assert_eq!(0, run(&mut application, &["deploy", "prod"])?);
    assert_eq!(Value::from("prod"), runs.argument("deploy", "target"));
    assert!(!runs.has("deploy:rollback"));
    Ok(())
}

#[test]
fn testATokenNamingNoSubCommandBelowTheRootIsThatNodeArgument() -> R {
    let (mut application, runs) = create_tree_application()?;
    set_code(
        &mut application,
        "docker:compose",
        runs.code("docker:compose"),
    )?;

    let exit_code = run(
        &mut application,
        &["docker", "compose", "-f", "app.yaml", "api"],
    )?;

    assert_eq!(0, exit_code);
    assert_eq!(
        Value::from("api"),
        runs.argument("docker:compose", "project")
    );
    assert_eq!(
        Value::from("app.yaml"),
        runs.option("docker:compose", "file")
    );
    assert!(!runs.has("docker:compose:up"));
    Ok(())
}

#[test]
fn testUnknownSegmentGetsScopedAlternatives() -> R {
    let (mut application, _) = create_tree_application()?;

    let error = run(&mut application, &["docker", "compos"]).unwrap_err();
    let ConsoleError::CommandNotFound(message, alternatives) = &error else {
        panic!("{error:?}");
    };
    assert!(
        message.contains("There is no command \"compos\" under \"docker\"."),
        "{message}"
    );
    assert!(!message.contains(" -- "), "{message}");
    assert_eq!(["docker:compose"], **alternatives);
    Ok(())
}

#[test]
fn testImplicitIntermediateLevelsRoute() -> R {
    let (mut application, runs) = create_tree_application()?;

    assert_eq!(0, run(&mut application, &["tree", "a", "b", "--fast"])?);
    assert_eq!(Value::Bool(true), runs.option("tree:a:b", "fast"));
    Ok(())
}

#[test]
fn testColonInvocationIsUnchanged() -> R {
    let (mut application, runs) = create_tree_application()?;

    assert_eq!(0, run(&mut application, &["deploy:rollback"])?);
    assert!(runs.has("deploy:rollback"));
    Ok(())
}

fn assert_lists_its_scope(tokens: &[&str], listed: &str) -> R {
    let (mut application, _) = create_tree_application()?;

    let (exit_code, output, error_output) = console_display(&mut application, tokens)?;

    assert_eq!(1, exit_code);
    assert_eq!("", output);
    assert!(error_output.contains(listed), "{error_output}");
    Ok(())
}

#[test]
fn testBareGroupWithoutCodeListsItsSubCommands() -> R {
    assert_lists_its_scope(&["docker"], "docker:compose:up")
}

#[test]
fn testTerminalMidNodeWithoutCodeListsItsScope() -> R {
    assert_lists_its_scope(&["docker", "compose"], "docker:compose:up")
}

#[test]
fn testImplicitNodeListsItsScope() -> R {
    assert_lists_its_scope(&["tree", "a"], "tree:a:b")
}

#[test]
fn testCodelessCommandWithoutDescendantsStillThrows() -> R {
    let (mut application, _) = create_tree_application()?;
    application.add_command(plain("solo"))?;

    let error = run(&mut application, &["solo"]).unwrap_err();
    assert!(matches!(error, ConsoleError::Logic(_)), "{error:?}");
    assert!(
        error
            .message()
            .contains("You must override the execute() method")
    );
    Ok(())
}

#[test]
fn testHelpOnALeafShowsThatLeaf() -> R {
    let (mut application, _) = create_tree_application()?;

    let (exit_code, display) = display(&mut application, &["docker", "compose", "up", "--help"])?;

    assert_eq!(0, exit_code);
    assert!(display.contains("docker:compose:up"), "{display}");
    assert!(display.contains("--detach"), "{display}");
    assert!(!display.contains("--context"), "{display}");
    Ok(())
}

#[test]
fn testHelpOnAMidNodeShowsThatNode() -> R {
    let (mut application, _) = create_tree_application()?;

    let (exit_code, display) = display(&mut application, &["docker", "compose", "--help"])?;

    assert_eq!(0, exit_code);
    assert!(display.contains("--file"), "{display}");
    assert!(!display.contains("--context"), "{display}");
    Ok(())
}

#[test]
fn testHelpOnATreeRootShowsTheRoot() -> R {
    let (mut application, _) = create_tree_application()?;

    let (exit_code, display) = display(&mut application, &["docker", "--help"])?;

    assert_eq!(0, exit_code);
    assert!(display.contains("--context"), "{display}");
    Ok(())
}

#[test]
fn testTheLeafCanReadAncestorInputThroughTheChain() -> R {
    let (mut application, _) = create_tree_application()?;

    let context = Observed::default();
    let seen = Arc::clone(&context);
    set_code(
        &mut application,
        "docker:compose:up",
        chain_code(move |chain| {
            let input = chain.get_input("docker").expect("the input of docker");
            set(&seen, input.get_option("context").expect("--context"));
        }),
    )?;

    run(
        &mut application,
        &["docker", "--context=prod", "compose", "up"],
    )?;

    assert_eq!(Value::from("prod"), get(&context));
    Ok(())
}

/// `static function () use ($application) { ... }`: the names of the
/// commands of the application's chain.
fn application_chain_code(
    application: &Application,
    f: impl Fn(&ApplicationHandle, &CommandChain) + Send + Sync + 'static,
) -> Code {
    let handle = application.handle().clone();
    Code::closure(move |_, _| {
        f(
            &handle,
            &handle.get_command_chain().expect("the running chain"),
        );

        Ok(0)
    })
}

#[test]
fn testTheChainIsExposedWhileACommandRuns() -> R {
    let (mut application, _) = create_tree_application()?;

    let observed = Observed::<(Vec<String>, Value)>::default();
    let seen = Arc::clone(&observed);
    let code = application_chain_code(&application, move |_, chain| {
        let input = chain
            .get_input("docker:compose")
            .expect("the input of docker:compose");
        set(
            &seen,
            (names(chain), input.get_option("file").expect("--file")),
        );
    });
    set_code(&mut application, "docker:compose:up", code)?;

    run(
        &mut application,
        &["docker", "compose", "-f", "app.yaml", "up"],
    )?;

    let (names, file) = get(&observed);
    assert_eq!(["docker", "docker:compose", "docker:compose:up"], *names);
    assert_eq!(Value::from("app.yaml"), file);
    assert!(application.get_command_chain().is_none());
    Ok(())
}

#[test]
fn testAFlatRunExposesASingleLevelChain() -> R {
    let (mut application, _) = create_tree_application()?;

    let observed = Observed::<Vec<String>>::default();
    let seen = Arc::clone(&observed);
    let code = application_chain_code(&application, move |_, chain| set(&seen, names(chain)));
    set_code(&mut application, "deploy:rollback", code)?;

    run(&mut application, &["deploy:rollback"])?;

    assert_eq!(["deploy:rollback"], *get(&observed));
    Ok(())
}

/// `complete($words, $current, $application)`.
fn complete(
    words: &[&str],
    current: usize,
    application: Option<&mut Application>,
) -> Result<Vec<String>, ConsoleError> {
    let mut tree;
    let application = if let Some(application) = application {
        application
    } else {
        tree = create_tree_application()?.0;
        &mut tree
    };
    let mut tester = CommandTester::new(application.get("_complete")?);
    let mut input = PhpArray::new();
    input.insert("--shell", Value::from("bash"));
    input.insert("--api-version", Value::from(COMPLETION_API_VERSION));
    input.insert(
        "--input",
        Value::Array(PhpArray::list(words.iter().map(|w| Value::from(*w)))),
    );
    input.insert("--current", Value::from(current.to_string().as_str()));
    tester.execute(input, ExecuteOptions::default())?;

    Ok(tester
        .get_display(true)?
        .split('\n')
        .map(|s| s.split('\t').next().unwrap_or_default().to_owned())
        .filter(|s| !s.is_empty() && s != "0")
        .collect())
}

#[test]
fn testCompletionSuggestsChildSegments() -> R {
    assert_eq!(
        ["compose"],
        *complete(&["bin/console", "docker", ""], 2, None)?
    );
    assert_eq!(
        ["compose"],
        *complete(&["bin/console", "docker", "comp"], 2, None)?
    );
    assert_eq!(
        ["b"],
        *complete(&["bin/console", "tree", "a", ""], 3, None)?
    );
    Ok(())
}

#[test]
fn testCompletionOffersTheNodeArgumentValuesNextToTheSegments() -> R {
    assert_eq!(
        ["rollback", "prod", "staging"],
        *complete(&["bin/console", "deploy", ""], 2, None)?
    );
    assert_eq!(
        ["up", "api", "web"],
        *complete(&["bin/console", "docker", "compose", ""], 3, None)?
    );
    assert_eq!(
        ["up", "api", "web"],
        *complete(&["bin/console", "docker", "compose", "u"], 3, None)?
    );
    Ok(())
}

fn contains(suggestions: &[String], value: &str) -> bool {
    suggestions.iter().any(|s| s == value)
}

#[test]
fn testCompletionSuggestsTheCurrentLevelOptions() -> R {
    let suggestions = complete(&["bin/console", "docker", "-"], 2, None)?;
    assert!(contains(&suggestions, "--context"), "{suggestions:?}");
    Ok(())
}

#[test]
fn testCompletionOfALeafUsesTheLeafDefinition() -> R {
    let suggestions = complete(&["bin/console", "docker", "compose", "up", ""], 4, None)?;

    assert!(contains(&suggestions, "web"), "{suggestions:?}");
    assert!(contains(&suggestions, "db"), "{suggestions:?}");
    Ok(())
}

#[test]
fn testTheRootListingCollapsesTrees() -> R {
    let (mut application, _) = create_tree_application()?;

    let (_, display) = display(&mut application, &["list"])?;

    assert!(display.contains("docker"), "{display}");
    assert!(display.contains("deploy"), "{display}");
    assert!(!display.contains("docker:compose"), "{display}");
    assert!(!display.contains("deploy:rollback"), "{display}");
    Ok(())
}

#[test]
fn testTheNamespaceListingKeepsTreeCommands() -> R {
    let (mut application, _) = create_tree_application()?;

    let (_, display) = display(&mut application, &["list", "docker"])?;

    assert!(display.contains("docker:compose:up"), "{display}");
    Ok(())
}

#[test]
fn testTheHelpOfANodeListsItsSubCommands() -> R {
    let (mut application, _) = create_tree_application()?;

    let (_, display) = display(&mut application, &["help", "docker:compose"])?;

    assert!(display.contains("Available sub-commands:"), "{display}");
    assert!(display.contains("up"), "{display}");
    Ok(())
}

/// `['command' => ..., 0 => ...]`: a pair without a name is positional.
fn input(pairs: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        if key.is_empty() {
            array.push(value.clone()).expect("push");
        } else {
            array.insert(*key, value.clone());
        }
    }
    array
}

fn test_run(tester: &mut ApplicationTester, pairs: &[(&str, Value)]) -> Result<i64, ConsoleError> {
    tester.run(input(pairs), RunOptions::default())
}

#[test]
fn testSpacedInvocationThroughApplicationTester() -> R {
    let (application, runs) = create_tree_application()?;

    let mut tester = ApplicationTester::new(application);
    let status_code = test_run(
        &mut tester,
        &[
            ("command", "docker".into()),
            ("--context", "prod".into()),
            ("", "compose".into()),
            ("", "up".into()),
            ("", "web".into()),
        ],
    )?;

    assert_eq!(0, status_code);
    assert_eq!(
        Value::from("web"),
        runs.argument("docker:compose:up", "service")
    );
    Ok(())
}

#[test]
fn testANamespaceWithoutARegisteredRootIsWalkable() -> R {
    let (mut application, runs) = create_tree_application()?;

    assert_eq!(0, run(&mut application, &["ns", "sub", "--fast"])?);
    assert_eq!(Value::Bool(true), runs.option("ns:sub", "fast"));
    Ok(())
}

#[test]
fn testABareNamespaceWithoutARegisteredRootListsItsCommands() -> R {
    assert_lists_its_scope(&["ns"], "ns:sub")
}

#[test]
fn testAnUnknownSegmentUnderANamespaceGetsScopedSuggestions() -> R {
    let (mut application, _) = create_tree_application()?;

    let error = run(&mut application, &["ns", "subb"]).unwrap_err();
    let ConsoleError::CommandNotFound(message, alternatives) = &error else {
        panic!("{error:?}");
    };
    assert!(
        message.contains("There is no command \"subb\" under \"ns\""),
        "{message}"
    );
    assert_eq!(["ns:sub"], **alternatives);
    Ok(())
}

#[test]
fn testCompletionWorksUnderANamespaceWithoutARegisteredRoot() -> R {
    assert_eq!(["sub"], *complete(&["bin/console", "ns", "s"], 2, None)?);
    Ok(())
}

#[test]
fn testCompletionOfAPartialCommandNameEndingWithAColon() -> R {
    let suggestions = complete(&["bin/console", "docker:"], 1, None)?;

    assert!(contains(&suggestions, "docker:compose"), "{suggestions:?}");
    assert!(
        contains(&suggestions, "docker:compose:up"),
        "{suggestions:?}"
    );
    Ok(())
}

#[test]
fn testLeafInputInheritsInteractivity() -> R {
    let (mut application, runs) = create_tree_application()?;

    let mut input = argv(&["docker", "compose", "up"]);
    input.set_interactive(false);
    application.run(&mut input, &mut NullOutput::default())?;

    assert!(!runs.input("docker:compose:up").is_interactive());
    Ok(())
}

#[test]
fn testAnAliasAtAnIntermediateLevelWalksTheCanonicalName() -> R {
    let runs = Runs::default();
    let mut application = application();
    application.add_command(plain("docker"))?;
    let mut compose = plain("docker:compose");
    compose.set_aliases(["docker:c"])?;
    application.add_command(compose)?;
    application.add_command(runs.command("docker:compose:up"))?;

    run(&mut application, &["docker", "c", "up"])?;

    assert!(runs.has("docker:compose:up"));
    assert_eq!(
        ["up"],
        *complete(
            &["bin/console", "docker", "c", "u"],
            3,
            Some(&mut application)
        )?
    );
    Ok(())
}

#[test]
fn testAnAliasUnderTheCommandOwnNameIsNotADescendant() -> R {
    let runs = Runs::default();
    let mut deploy = runs.command("deploy");
    deploy.set_aliases(["deploy:prod"])?;
    argument(&mut deploy, "target", &[])?;
    let deploy = SharedCommand::new(deploy);
    let mut application = self::application();
    application.add_command(deploy.clone())?;

    run(&mut application, &["deploy", "prod"])?;
    assert_eq!(Value::from("prod"), runs.argument("deploy", "target"));

    run(&mut application, &["deploy:prod", "staging"])?;
    assert_eq!(Value::from("staging"), runs.argument("deploy", "target"));

    let mut application = self::application();
    let factory: CommandFactory = Arc::new(move || Ok(deploy.clone()));
    application.set_command_loader(Arc::new(FactoryCommandLoader::new(vec![
        ("deploy".to_owned(), Arc::clone(&factory)),
        ("deploy:prod".to_owned(), factory),
    ])));

    run(&mut application, &["deploy", "prod"])?;
    assert_eq!(Value::from("prod"), runs.argument("deploy", "target"));
    Ok(())
}

#[test]
fn testAnAliasResolvingOutsideTheTreeKeepsItsSubCommandsReachable() -> R {
    let runs = Runs::default();
    let mut application = application();

    let mut other = runs.command("other");
    other.set_aliases(["docker:compose"])?;
    argument(&mut other, "what", &[])?;
    application.add_command(other)?;
    application.add_command(runs.command("docker:compose:up"))?;

    run(&mut application, &["docker", "compose", "up"])?;
    assert!(runs.has("docker:compose:up"));
    assert!(!runs.has("other"));

    run(&mut application, &["docker", "compose"])?;
    assert!(runs.has("other"));
    Ok(())
}

#[test]
fn testAnUnknownSegmentDispatchesTheErrorEvent() -> R {
    let (mut application, _) = create_tree_application()?;
    application.set_catch_exceptions(true);
    let dispatcher = EventDispatcher::new();
    let errors = Observed::<Vec<ConsoleError>>::default();
    let seen = Arc::clone(&errors);
    dispatcher
        .add_listener(
            "console.error",
            Listener::closure(move |event, _, _| {
                let event = event
                    .downcast_mut::<ConsoleErrorEvent>()
                    .expect("error event");
                seen.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(event.get_error().clone());
                Ok(())
            }),
            0,
        )
        .expect("a dispatcher takes listeners");
    application.set_dispatcher(Arc::new(dispatcher));

    let (exit_code, _) = display(&mut application, &["docker", "compos"])?;

    assert_eq!(1, exit_code);
    let errors = get(&errors);
    assert!(
        matches!(errors.as_slice(), [ConsoleError::CommandNotFound(..)]),
        "{errors:?}"
    );
    Ok(())
}

#[test]
fn testABareNamespaceHoldingOnlyHiddenCommandsReportsTheNamespace() -> R {
    let mut application = application();
    application.add_command(plain("ns"))?;
    let mut secret = plain("ns:secret");
    secret.set_code(Code::closure(|_, _| Ok(0)));
    secret.set_hidden(true);
    application.add_command(secret)?;

    let mut output = TestOutput::new(false, VERBOSITY_NORMAL, None);
    let error = application
        .run(&mut argv(&["ns"]), &mut output)
        .unwrap_err();
    assert!(
        matches!(error, ConsoleError::NamespaceNotFound(..)),
        "{error:?}"
    );
    assert_eq!(
        "There are no commands defined in the \"ns\" namespace.",
        error.message()
    );

    assert_eq!("", output.get_output_contents());
    assert_eq!("", output.get_error_output_contents());
    Ok(())
}

#[test]
fn testHelpAcceptsASpacedPath() -> R {
    let (mut application, _) = create_tree_application()?;

    let (exit_code, display) = display(&mut application, &["help", "docker", "compose"])?;

    assert_eq!(0, exit_code);
    assert!(display.contains("docker:compose"), "{display}");
    assert!(display.contains("--file"), "{display}");
    assert!(!display.contains("--context"), "{display}");
    Ok(())
}

#[test]
fn testHelpAcceptsASpacedPathToAnImplicitNode() -> R {
    let (mut application, _) = create_tree_application()?;

    let (exit_code, display) = display(&mut application, &["help", "tree", "a"])?;

    assert_eq!(0, exit_code);
    assert!(display.contains("tree:a"), "{display}");
    Ok(())
}

#[test]
fn testHelpKeepsIgnoringTokensThatNameNoSubCommand() -> R {
    let (mut application, _) = create_tree_application()?;

    let (exit_code, display) = display(&mut application, &["help", "deploy:rollback", "now"])?;

    assert_eq!(0, exit_code);
    assert!(display.contains("deploy:rollback"), "{display}");
    Ok(())
}

#[test]
fn testHelpWrapsALazilyRegisteredHelpCommand() -> R {
    let (mut application, _) = create_tree_application()?;
    let factory = || {
        Ok(SharedCommand::new(Command::with_handler(
            HelpCommand::default(),
            None,
        )?))
    };
    let help = SharedCommand::lazy("help", &[], "", false, Arc::new(factory), None)?;
    application.add_command(help)?;

    let (exit_code, display) = display(&mut application, &["docker", "compose", "--help"])?;

    assert_eq!(0, exit_code);
    assert!(display.contains("docker:compose"), "{display}");
    Ok(())
}

#[test]
fn testANestedRunRestoresTheChain() -> R {
    let (mut application, _) = create_tree_application()?;

    let observed = Observed::<Vec<String>>::default();
    let seen = Arc::clone(&observed);
    let handle = application.handle().clone();
    set_code(
        &mut application,
        "docker:compose:up",
        Code::closure(move |_, _| {
            let mut input = Input::array(input(&[("command", "list".into())]), None)?;
            handle
                .application()
                .do_run(&mut input, &mut NullOutput::default())?;
            let chain = handle.get_command_chain().expect("the running chain");
            set(&seen, names(&chain));

            Ok(0)
        }),
    )?;

    run(&mut application, &["docker", "compose", "up"])?;

    assert_eq!(
        ["docker", "docker:compose", "docker:compose:up"],
        *get(&observed)
    );
    Ok(())
}

#[test]
fn testACommandRunFromAnotherOneGetsItsOwnChain() -> R {
    let (mut application, _) = create_tree_application()?;

    let observed = Observed::<(Vec<String>, bool)>::default();
    let seen = Arc::clone(&observed);
    let mut inner = plain("inner");
    inner.set_code(chain_code(move |chain| {
        set(&seen, (names(chain), chain.get_input("inner").is_some()));
    }));
    application.add_command(inner)?;
    let handle = application.handle().clone();
    set_code(
        &mut application,
        "docker:compose:up",
        Code::closure(move |_, output| {
            let inner = handle.application().find("inner")?;
            let mut inner = inner.lock();
            inner.run(&mut Input::array(PhpArray::new(), None)?, output)
        }),
    )?;

    run(&mut application, &["docker", "compose", "up"])?;

    assert_eq!((vec!["inner".to_owned()], true), get(&observed));
    Ok(())
}

#[test]
fn testTheChainIsResetWhenTheCommandThrows() -> R {
    let (mut application, _) = create_tree_application()?;
    set_code(
        &mut application,
        "docker:compose:up",
        Code::closure(|_, _| Err(ConsoleError::Runtime("boom".to_owned()))),
    )?;

    let error = run(&mut application, &["docker", "compose", "up"]).unwrap_err();
    assert_eq!("boom", error.message());

    assert!(application.get_command_chain().is_none());
    Ok(())
}

#[test]
fn testCompletionAfterTheDoubleDashUsesTheNodeArguments() -> R {
    assert_eq!(
        ["prod", "staging"],
        *complete(&["bin/console", "deploy", "--", ""], 3, None)?
    );
    assert_eq!(
        ["api", "web"],
        *complete(&["bin/console", "docker", "compose", "--", ""], 4, None)?
    );
    Ok(())
}

/// `createLazyApplication($instantiated)`.
fn create_lazy_application() -> (Application, Observed<Vec<String>>) {
    let instantiated = Observed::<Vec<String>>::default();
    let factories = ["app:one", "app:two", "other:sub"]
        .map(|name| {
            let instantiated = Arc::clone(&instantiated);
            let factory: CommandFactory = Arc::new(move || {
                instantiated
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(name.to_owned());

                let mut command = Command::new(Some(name), None)?;
                command.set_code(Code::closure(|_, _| Ok(0)));
                Ok(SharedCommand::new(command))
            });
            (name.to_owned(), factory)
        })
        .to_vec();

    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_command_loader(Arc::new(FactoryCommandLoader::new(factories)));

    (application, instantiated)
}

#[test]
fn testCompletionKeepsUnrelatedLazyCommandsLazy() -> R {
    let (mut application, instantiated) = create_lazy_application();

    complete(&["bin/console", "app:one", ""], 2, Some(&mut application))?;
    complete(&["bin/console", "app:one", "-"], 2, Some(&mut application))?;

    assert_eq!(["app:one"], *get(&instantiated));
    Ok(())
}

#[test]
fn testTheHelpOfAnUnknownPathKeepsLazyCommandsLazy() -> R {
    let (mut application, instantiated) = create_lazy_application();

    run(&mut application, &["help", "app:one", "nope"])?;

    assert_eq!(["app:one"], *get(&instantiated));
    Ok(())
}

#[test]
fn testTheHelpOfANamespaceKeepsUnrelatedLazyCommandsLazy() -> R {
    let (mut application, instantiated) = create_lazy_application();

    run(&mut application, &["help", "other"])?;

    assert_eq!(["other:sub"], *get(&instantiated));
    Ok(())
}

#[test]
fn testTheHelpOfACommandKeepsUnrelatedLazyCommandsLazy() -> R {
    let (mut application, instantiated) = create_lazy_application();

    run(&mut application, &["app:one", "--help"])?;

    assert_eq!(["app:one"], *get(&instantiated));
    Ok(())
}

#[test]
fn testHelpAcceptsASpacedPathThroughApplicationTester() -> R {
    let (application, _) = create_tree_application()?;

    let mut tester = ApplicationTester::new(application);
    let exit_code = test_run(
        &mut tester,
        &[
            ("command", "help".into()),
            ("command_name", "docker".into()),
            ("", "compose".into()),
        ],
    )?;

    assert_eq!(0, exit_code);
    assert!(tester.get_display(false)?.contains("--file"));
    Ok(())
}

#[test]
fn testANamedParameterTargetsTheNodeItself() -> R {
    let (application, runs) = create_tree_application()?;

    let mut tester = ApplicationTester::new(application);
    let exit_code = test_run(
        &mut tester,
        &[("command", "deploy".into()), ("target", "prod".into())],
    )?;
    assert_eq!(0, exit_code);
    assert_eq!(Value::from("prod"), runs.argument("deploy", "target"));

    let exit_code = test_run(
        &mut tester,
        &[("command", "deploy".into()), ("", "rollback".into())],
    )?;
    assert_eq!(0, exit_code);
    assert!(runs.has("deploy:rollback"));
    Ok(())
}

#[test]
fn testANamedParameterIsNeverASubCommand() -> R {
    let (application, runs) = create_tree_application()?;

    let mut tester = ApplicationTester::new(application);
    let exit_code = test_run(
        &mut tester,
        &[("command", "deploy".into()), ("target", "rollback".into())],
    )?;

    assert_eq!(0, exit_code);
    assert_eq!(Value::from("rollback"), runs.argument("deploy", "target"));
    assert!(!runs.has("deploy:rollback"));
    Ok(())
}

#[test]
fn testANamedParameterBelowTheRootTargetsTheLeaf() -> R {
    let (application, runs) = create_tree_application()?;

    let mut tester = ApplicationTester::new(application);
    let exit_code = test_run(
        &mut tester,
        &[
            ("command", "docker".into()),
            ("", "compose".into()),
            ("", "up".into()),
            ("service", "web".into()),
        ],
    )?;

    assert_eq!(0, exit_code);
    assert_eq!(
        Value::from("web"),
        runs.argument("docker:compose:up", "service")
    );
    Ok(())
}

#[test]
fn testAnOptionSetToFalseThroughArrayInputReachesTheLeaf() -> R {
    let (application, runs) = create_tree_application()?;

    let mut tester = ApplicationTester::new(application);
    let exit_code = test_run(
        &mut tester,
        &[
            ("command", "docker".into()),
            ("", "compose".into()),
            ("", "up".into()),
            ("--ansi", Value::Bool(false)),
        ],
    )?;

    assert_eq!(0, exit_code);
    assert_eq!(Value::Bool(false), runs.option("docker:compose:up", "ansi"));
    Ok(())
}

#[test]
fn testAPositionalParameterNamingNoSubCommandIsTheNodeArgument() -> R {
    let (application, runs) = create_tree_application()?;

    let mut tester = ApplicationTester::new(application);
    let exit_code = test_run(
        &mut tester,
        &[("command", "deploy".into()), ("", "prod".into())],
    )?;
    assert_eq!(0, exit_code);
    assert_eq!(Value::from("prod"), runs.argument("deploy", "target"));

    let exit_code = test_run(
        &mut tester,
        &[
            ("command", "deploy".into()),
            ("", "--".into()),
            ("", "rollback".into()),
        ],
    )?;
    assert_eq!(0, exit_code);
    assert_eq!(Value::from("rollback"), runs.argument("deploy", "target"));
    assert!(!runs.has("deploy:rollback"));
    Ok(())
}

#[test]
fn testAnImplicitRootDoesNotAppearInTheChain() -> R {
    let (mut application, _) = create_tree_application()?;

    let observed = Observed::<(Vec<String>, bool)>::default();
    let seen = Arc::clone(&observed);
    set_code(
        &mut application,
        "ns:sub",
        chain_code(move |chain| set(&seen, (names(chain), chain.get_input("ns").is_some()))),
    )?;

    run(&mut application, &["ns", "sub"])?;

    assert_eq!((vec!["ns:sub".to_owned()], false), get(&observed));
    Ok(())
}

/// `createIgnoringValidationErrorsApplication()`.
fn create_ignoring_validation_errors_application() -> Result<(Application, Runs), ConsoleError> {
    let (mut application, runs) = create_tree_application()?;

    let docker = application.get("docker")?;
    {
        let mut docker = docker.lock();
        docker.ignore_validation_errors();
        docker.set_code(runs.code("docker"));
    }

    let image_runs = runs.clone();
    let factory = move || {
        let mut image = image_runs.command("docker:image");
        image.ignore_validation_errors();

        Ok(SharedCommand::new(image))
    };
    let image = SharedCommand::lazy("docker:image", &[], "", false, Arc::new(factory), None)?;
    application.add_command(image)?;

    application.add_command(runs.command("docker:image:prune"))?;
    application.add_command(plain("docker:volume"))?;
    let mut volume_rm = plain("docker:volume:rm");
    volume_rm.set_code(Code::closure(|_, _| Ok(0)));
    application.add_command(volume_rm)?;

    Ok((application, runs))
}

#[test]
fn testANodeIgnoringValidationErrorsTakesAnUnknownOption() -> R {
    let (mut application, runs) = create_ignoring_validation_errors_application()?;

    assert_eq!(0, run(&mut application, &["docker", "--nope", "value"])?);
    assert_eq!(
        ["--nope", "value"],
        *runs.input("docker").get_raw_tokens(true)?
    );
    Ok(())
}

#[test]
fn testANodeIgnoringValidationErrorsTakesATokenNamingNoSubCommand() -> R {
    let (mut application, runs) = create_ignoring_validation_errors_application()?;

    assert_eq!(0, run(&mut application, &["docker", "stray"])?);
    assert_eq!(["stray"], *runs.input("docker").get_raw_tokens(true)?);
    Ok(())
}

#[test]
fn testALazyNodeIgnoringValidationErrorsBelowTheRootTakesAnUnknownOption() -> R {
    let (mut application, runs) = create_ignoring_validation_errors_application()?;

    let exit_code = run(&mut application, &["docker", "image", "--nope", "value"])?;

    assert_eq!(0, exit_code);
    assert_eq!(
        ["--nope", "value"],
        *runs.input("docker:image").get_raw_tokens(true)?
    );
    assert!(!runs.has("docker"));
    Ok(())
}

#[test]
fn testALazyNodeIgnoringValidationErrorsBelowTheRootTakesATokenNamingNoSubCommand() -> R {
    let (mut application, runs) = create_ignoring_validation_errors_application()?;

    assert_eq!(0, run(&mut application, &["docker", "image", "stray"])?);
    assert_eq!(["stray"], *runs.input("docker:image").get_raw_tokens(true)?);
    assert!(!runs.has("docker"));
    Ok(())
}

#[test]
fn testANodeIgnoringValidationErrorsStillRoutesToItsSubCommands() -> R {
    let (mut application, runs) = create_ignoring_validation_errors_application()?;

    assert_eq!(0, run(&mut application, &["docker", "image", "prune"])?);
    assert!(runs.has("docker:image:prune"));
    assert!(!runs.has("docker"));
    assert!(!runs.has("docker:image"));
    Ok(())
}

#[test]
fn testAStrictNodeBelowANodeIgnoringValidationErrorsRejectsAnUnknownSegment() -> R {
    let (mut application, _) = create_ignoring_validation_errors_application()?;

    let error = run(&mut application, &["docker", "volume", "nope"]).unwrap_err();
    assert!(
        matches!(error, ConsoleError::CommandNotFound(..)),
        "{error:?}"
    );
    assert!(
        error
            .message()
            .contains("There is no command \"nope\" under \"docker volume\"."),
        "{}",
        error.message()
    );
    Ok(())
}

#[test]
fn testHiddenSubCommandsAreNotSuggested() -> R {
    let (mut application, _) = create_tree_application()?;
    for name in ["docker:composer", "docker:internal:compile"] {
        let mut command = plain(name);
        command.set_hidden(true);
        command.set_code(Code::closure(|_, _| Ok(0)));
        application.add_command(command)?;
    }

    assert_eq!(
        ["compose"],
        *complete(&["bin/console", "docker", ""], 2, Some(&mut application))?
    );

    let mut input = Input::argv(&["cli.php", "docker", "composr"], None)?;
    let result = application.run(&mut input, &mut BufferedOutput::new(None, false, None));
    let Err(ConsoleError::CommandNotFound(_, alternatives)) = result else {
        panic!("A CommandNotFoundException should have been thrown: {result:?}");
    };
    assert_eq!(["docker:compose"], *alternatives);
    Ok(())
}

/// `$dispatcher->addListener($name, $listener)`.
fn listen(
    dispatcher: &EventDispatcher,
    name: &str,
    listener: impl Fn(&mut dyn EventObject) + Send + Sync + 'static,
) {
    dispatcher
        .add_listener(
            name,
            Listener::closure(move |event, _, _| {
                listener(event);
                Ok(())
            }),
            0,
        )
        .expect("a dispatcher takes listeners");
}

#[rstest]
#[case::root(&["docker", "--nope"], "docker")]
#[case::root_with_sub_command(&["docker", "--nope", "compose", "up"], "docker")]
#[case::sub_command(&["docker", "compose", "--nope", "up"], "docker:compose")]
#[case::no_command_is_registered_at_this_level(&["tree", "a", "--nope", "b"], "tree:a")]
fn testInvalidOptionsOfACommandWithSubCommandsDispatchTheConsoleEvents(
    #[case] argv: &[&str],
    #[case] usage: &str,
) -> R {
    let (mut application, runs) = create_tree_application()?;
    application.set_catch_exceptions(true);
    let dispatcher = EventDispatcher::new();
    let events = Observed::<Vec<String>>::default();
    for name in ["console.command", "console.error", "console.terminate"] {
        let events = Arc::clone(&events);
        listen(&dispatcher, name, move |event| {
            let command = if let Some(event) = event.downcast_mut::<ConsoleCommandEvent>() {
                event.get_command().cloned()
            } else if let Some(event) = event.downcast_mut::<ConsoleErrorEvent>() {
                event.get_command().cloned()
            } else {
                event
                    .downcast_mut::<ConsoleTerminateEvent>()
                    .expect("a terminate event")
                    .get_command()
                    .cloned()
            };
            let command = command
                .and_then(|command| command.name())
                .unwrap_or_default();
            events
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(format!("{name} {command}"));
        });
    }
    application.set_dispatcher(Arc::new(dispatcher));

    let (exit_code, display) = display(&mut application, argv)?;

    assert_eq!(1, exit_code);
    assert_eq!(
        ["console.command", "console.error", "console.terminate"]
            .map(|name| format!("{name} {usage}"))
            .to_vec(),
        get(&events)
    );
    assert!(
        display.contains("The \"--nope\" option does not exist."),
        "{display}"
    );
    assert!(display.contains(&format!("\n\n{usage}")), "{display}");
    assert!(
        runs.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    );
    Ok(())
}

#[test]
fn testAnOptionAddedByAListenerIsAcceptedByACommandWithSubCommands() -> R {
    let (mut application, runs) = create_tree_application()?;
    let dispatcher = EventDispatcher::new();
    listen(&dispatcher, "console.command", |event| {
        let event = event
            .downcast_mut::<ConsoleCommandEvent>()
            .expect("a command event");
        let command = event.get_command().expect("a command").clone();
        let command = command.get_command().expect("the command");
        option(&mut command.lock(), "added", Shortcut::None, VALUE_NONE).expect("addOption");
    });
    application.set_dispatcher(Arc::new(dispatcher));

    display(&mut application, &["deploy", "--added"])?;

    assert!(runs.has("deploy"));
    Ok(())
}
