//! `ApplicationTest`'s tests of running an application: `run()`, the
//! events, `renderThrowable()`, the shell verbosity, the command
//! loaders, with upstream's names and assertions.
//!
//! An exception a test's closure throws is a `ConsoleError::Thrown`
//! with the place upstream throws it (`Tests/ApplicationTest.php`, and
//! the fixture commands' files and lines), which `renderThrowable()`
//! prints. PHPUnit's mock of `doRun()` is `run_using()` with a closure.
//! `assertStringMatchesFormatFile()` is `matches_format()` (`%d` only).
//!
//! Upstream: symfony/console Tests/ApplicationTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::{Application, SharedCommand};
use php2rs_rustfony_console::command::command::{Code, Command, CommandHandler, FAILURE};
use php2rs_rustfony_console::command::default_commands::HelpCommand;
use php2rs_rustfony_console::command_loader::command_loader_interface::CommandLoaderInterface;
use php2rs_rustfony_console::command_loader::factory_command_loader::{
    CommandFactory, FactoryCommandLoader,
};
use php2rs_rustfony_console::env::{getenv, putenv, server, set_env, set_server};
use php2rs_rustfony_console::event::console_command_event::{
    ConsoleCommandEvent, RETURN_CODE_DISABLED,
};
use php2rs_rustfony_console::event::console_error_event::ConsoleErrorEvent;
use php2rs_rustfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::{self, InputArgument};
use php2rs_rustfony_console::input::input_definition::Item;
use php2rs_rustfony_console::input::input_option::{self, InputOption, Shortcut};
use php2rs_rustfony_console::output::null_output::NullOutput;
use php2rs_rustfony_console::output::output::{
    BufferedOutput, OutputInterface, StreamOutput, VERBOSITY_NORMAL, VERBOSITY_QUIET,
    VERBOSITY_SILENT, VERBOSITY_VERBOSE,
};
use php2rs_rustfony_console::tester::application_tester::{ApplicationTester, RunOptions};
use rstest::rstest;
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface, EventObject, Listener, Throwable,
};

type R = Result<(), ConsoleError>;

const TEST_FILE: &str = "Tests/ApplicationTest.php";

/// `new $class($message, $code)` thrown at `ApplicationTest.php:$line`.
fn thrown(class: &str, message: &str, code: i64, line: u32) -> ConsoleError {
    ConsoleError::thrown_at(
        class,
        message,
        code,
        None,
        Some((TEST_FILE, i64::from(line))),
    )
}

fn input(pairs: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, value.clone());
    }
    array
}

fn command(name: &str) -> PhpArray {
    input(&[("command", name.into())])
}

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/Fixtures/application/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// `assertStringMatchesFormat()` for a format whose only placeholder is
/// `%d` (one or more digits). The pattern ends with `$`, which also
/// matches before a final newline.
fn matches_format(format: &str, text: &str) -> bool {
    let mut rest = text;
    for (i, literal) in format.split("%d").enumerate() {
        if i > 0 {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 {
                return false;
            }
            rest = &rest[digits..];
        }
        let Some(after) = rest.strip_prefix(literal) else {
            return false;
        };
        rest = after;
    }
    rest.is_empty() || rest == "\n"
}

fn application() -> Application {
    let mut application = Application::default();
    application.set_auto_exit(false);
    application
}

/// `$application->register($name)->setCode($code)`.
fn register(
    application: &mut Application,
    name: &str,
    code: impl Fn(&mut Input, &mut dyn OutputInterface) -> Result<i64, ConsoleError>
    + Send
    + Sync
    + 'static,
) -> Result<SharedCommand, ConsoleError> {
    let command = application.register(name)?.expect("registered");
    command.lock().set_code(Code::closure(code));
    Ok(command)
}

/// The fixture commands of Tests/Fixtures that these tests run.
#[expect(clippy::struct_excessive_bools, reason = "the fixtures' settings")]
struct Fixture {
    class: &'static str,
    name: &'static str,
    aliases: &'static [&'static str],
    description: &'static str,
    hidden: bool,
    option: bool,
    execute: fn(&mut Input, &mut dyn OutputInterface) -> Result<i64, ConsoleError>,
}

impl CommandHandler for Fixture {
    fn class(&self) -> &str {
        self.class
    }

    fn configure(&mut self, command: &mut Command) -> R {
        command.set_name(self.name)?;
        command.set_description(self.description);
        if !self.aliases.is_empty() {
            command.set_aliases(self.aliases.iter().copied())?;
        }
        if self.hidden {
            command.set_hidden(true);
        }
        if self.option {
            command.add_option(
                "fooopt",
                Shortcut::One("fo"),
                Some(input_option::VALUE_OPTIONAL),
                "fooopt description",
                Value::Null,
                SuggestedValues::None,
            )?;
        }
        Ok(())
    }

    fn interact(&mut self, _: &mut Command, _: &mut Input, output: &mut dyn OutputInterface) -> R {
        if self.class == "FooCommand" || self.class == "FooOptCommand" {
            output.writeln("interact called")?;
        }
        Ok(())
    }

    fn execute(
        &mut self,
        _: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        (self.execute)(input, output)
    }
}

fn called(_: &mut Input, output: &mut dyn OutputInterface) -> Result<i64, ConsoleError> {
    output.writeln("called")?;
    Ok(0)
}

fn new_fixture(fixture: Fixture) -> Command {
    let class = fixture.class;
    Command::with_handler(fixture, None).unwrap_or_else(|e| panic!("fixture {class}: {e}"))
}

/// `new \FooCommand()`.
fn foo() -> Command {
    new_fixture(Fixture {
        class: "FooCommand",
        name: "foo:bar",
        aliases: &["afoobar"],
        description: "The foo:bar command",
        hidden: false,
        option: false,
        execute: called,
    })
}

/// `new \FooOptCommand()`.
fn foo_opt() -> Command {
    new_fixture(Fixture {
        class: "FooOptCommand",
        name: "foo:bar",
        aliases: &["afoobar"],
        description: "The foo:bar command",
        hidden: false,
        option: true,
        execute: |input, output| {
            output.writeln("called")?;
            let option = php_value::ops::to_string(&input.get_option("fooopt")?)
                .map_err(ConsoleError::Thrown)?;
            output.writeln(&option.to_string_lossy())?;
            Ok(0)
        },
    })
}

/// `new \Foo1Command()`.
fn foo1() -> Command {
    new_fixture(Fixture {
        class: "Foo1Command",
        name: "foo:bar1",
        aliases: &["afoobar1"],
        description: "The foo:bar1 command",
        hidden: false,
        option: false,
        execute: |_, _| Ok(0),
    })
}

/// `new \Foo3Command()`: three chained exceptions.
fn foo3() -> Command {
    new_fixture(Fixture {
        class: "Foo3Command",
        name: "foo3:bar",
        aliases: &[],
        description: "The foo3:bar command",
        hidden: false,
        option: false,
        execute: |_, _| {
            let file = "Tests/Fixtures/Foo3Command.php";
            let first = ConsoleError::thrown_at(
                "Exception",
                "First exception <p>this is html</p>",
                0,
                None,
                Some((file, 21)),
            );
            let second = ConsoleError::thrown_at(
                "Exception",
                "Second exception <comment>comment</comment>",
                0,
                Some(first),
                Some((file, 23)),
            );
            Err(ConsoleError::thrown_at(
                "Exception",
                "Third exception <fg=blue;bg=red>comment</>",
                404,
                Some(second),
                Some((file, 26)),
            ))
        },
    })
}

/// `new \FooWithoutAliasCommand()`.
fn foo_without_alias() -> Command {
    new_fixture(Fixture {
        class: "FooWithoutAliasCommand",
        name: "foo",
        aliases: &[],
        description: "The foo command",
        hidden: false,
        option: false,
        execute: called,
    })
}

/// `new \FooHiddenCommand()`.
fn foo_hidden() -> Command {
    new_fixture(Fixture {
        class: "FooHiddenCommand",
        name: "foo:hidden",
        aliases: &["afoohidden"],
        description: "",
        hidden: true,
        option: false,
        execute: called,
    })
}

fn listener(
    f: impl Fn(&mut dyn EventObject) -> Result<(), Throwable> + Send + Sync + 'static,
) -> Listener {
    Listener::closure(move |event, _, _| f(event))
}

fn add_listener(dispatcher: &EventDispatcher, name: &str, listener: Listener) {
    dispatcher
        .add_listener(name, listener, 0)
        .expect("a dispatcher takes listeners");
}

/// `getDispatcher($skipCommand)`.
fn get_dispatcher(skip_command: bool) -> Arc<EventDispatcher> {
    let dispatcher = EventDispatcher::new();
    add_listener(
        &dispatcher,
        "console.command",
        listener(move |event| {
            let event = event
                .downcast_mut::<ConsoleCommandEvent>()
                .expect("command event");
            event.get_output().write("before.")?;

            if skip_command {
                event.disable_command();
            }
            Ok(())
        }),
    );
    add_listener(
        &dispatcher,
        "console.terminate",
        listener(move |event| {
            let event = event
                .downcast_mut::<ConsoleTerminateEvent>()
                .expect("terminate event");
            event.get_output().writeln("after.")?;

            if !skip_command {
                event.set_exit_code(RETURN_CODE_DISABLED);
            }
            Ok(())
        }),
    );
    add_listener(
        &dispatcher,
        "console.error",
        listener(|event| {
            let event = event
                .downcast_mut::<ConsoleErrorEvent>()
                .expect("error event");
            event.get_output().write("error.")?;

            let error = ConsoleError::thrown_at(
                "LogicException",
                "error.",
                event.get_exit_code(),
                Some(event.get_error().clone()),
                Some((TEST_FILE, i64::from(line!()))),
            );
            event.set_error(error);
            Ok(())
        }),
    );

    Arc::new(dispatcher)
}

#[test]
fn testAutoExitSetting() {
    let mut application = Application::default();
    assert!(application.is_auto_exit_enabled());

    application.set_auto_exit(false);
    assert!(!application.is_auto_exit_enabled());
}

#[test]
fn testSetCatchExceptions() -> R {
    for catch_errors in [true, false] {
        let mut application = application();
        application.set_catch_errors(catch_errors);
        putenv("COLUMNS", Some("120"));
        let mut tester = ApplicationTester::new(application);

        tester.application().set_catch_exceptions(true);
        assert!(tester.application().are_exceptions_caught());

        let undecorated = RunOptions {
            decorated: Some(false),
            ..RunOptions::default()
        };
        tester.run(command("foo"), undecorated)?;
        assert_eq!(
            fixture("application_renderexception1.txt"),
            tester.get_display(true)?,
            "->setCatchExceptions() sets the catch exception flag"
        );

        tester.run(
            command("foo"),
            RunOptions {
                capture_stderr_separately: true,
                ..undecorated
            },
        )?;
        assert_eq!(
            fixture("application_renderexception1.txt"),
            tester.get_error_output(true)?,
            "->setCatchExceptions() sets the catch exception flag"
        );
        assert_eq!("", tester.get_display(true)?);

        tester.application().set_catch_exceptions(false);
        match tester.run(command("foo"), undecorated) {
            Err(e) => assert_eq!(
                "Command \"foo\" is not defined.",
                e.message(),
                "->setCatchExceptions() sets the catch exception flag"
            ),
            Ok(_) => panic!("->setCatchExceptions() sets the catch exception flag"),
        }
    }
    Ok(())
}

#[test]
fn testSetCatchErrors() -> R {
    for catch_exceptions in [true, false] {
        let mut application = application();
        application.set_catch_exceptions(catch_exceptions);
        let mut boom = Command::new(Some("boom"), None)?;
        boom.set_code(Code::closure(|_, _| {
            Err(thrown("Error", "This is an error.", 0, line!()))
        }));
        application.add_command(boom)?;

        putenv("COLUMNS", Some("120"));
        let mut tester = ApplicationTester::new(application);

        match tester.run(command("boom"), RunOptions::default()) {
            Err(e) => {
                assert!(e.is_error());
                assert_eq!("This is an error.", e.message());
            }
            Ok(_) => panic!("The exception is not caught."),
        }

        tester.application().set_catch_errors(true);
        tester.run(command("boom"), RunOptions::default())?;
        assert!(tester.get_display(true)?.contains("  This is an error."));
    }
    Ok(())
}

#[test]
#[expect(clippy::too_many_lines, reason = "one test, as upstream's")]
fn testRenderException() -> R {
    let undecorated = RunOptions {
        decorated: Some(false),
        capture_stderr_separately: true,
        ..RunOptions::default()
    };
    putenv("COLUMNS", Some("120"));
    let mut tester = ApplicationTester::new(application());

    tester.run(
        command("foo"),
        RunOptions {
            verbosity: Some(VERBOSITY_QUIET),
            ..undecorated
        },
    )?;
    assert_eq!(
        fixture("application_renderexception1.txt"),
        tester.get_error_output(true)?,
        "->renderException() renders a pretty exception"
    );

    tester.run(
        command("foo"),
        RunOptions {
            verbosity: Some(VERBOSITY_VERBOSE),
            ..undecorated
        },
    )?;
    assert!(
        tester.get_error_output(false)?.contains("Exception trace"),
        "->renderException() renders a pretty exception with a stack trace when verbosity is verbose"
    );

    tester.run(
        command("foo"),
        RunOptions {
            verbosity: Some(VERBOSITY_SILENT),
            ..undecorated
        },
    )?;
    assert_eq!(
        "",
        tester.get_error_output(true)?,
        "->renderException() renders nothing in SILENT verbosity"
    );

    tester.run(
        input(&[("command", "list".into()), ("--foo", true.into())]),
        undecorated,
    )?;
    assert_eq!(
        fixture("application_renderexception2.txt"),
        tester.get_error_output(true)?,
        "->renderException() renders the command synopsis when an exception occurs in the context of a command"
    );

    tester.application().add_command(foo3())?;
    tester.run(command("foo3:bar"), undecorated)?;
    assert_eq!(
        fixture("application_renderexception3.txt"),
        tester.get_error_output(true)?,
        "->renderException() renders a pretty exceptions with previous exceptions"
    );

    tester.run(
        command("foo3:bar"),
        RunOptions {
            decorated: Some(false),
            verbosity: Some(VERBOSITY_VERBOSE),
            ..RunOptions::default()
        },
    )?;
    let display = tester.get_display(false)?;
    let matches = |title: &str, message: &str| {
        display
            .split(title)
            .skip(1)
            .any(|after| after.trim_start().starts_with(message))
    };
    assert!(
        matches("[Exception]", "First exception"),
        "->renderException() renders a pretty exception without code exception when code exception is default and verbosity is verbose"
    );
    assert!(
        matches("[Exception]", "Second exception"),
        "->renderException() renders a pretty exception without code exception when code exception is 0 and verbosity is verbose"
    );
    assert!(
        matches("[Exception (404)]", "Third exception"),
        "->renderException() renders a pretty exception with code exception when code exception is 404 and verbosity is verbose"
    );

    tester.run(
        command("foo3:bar"),
        RunOptions {
            decorated: Some(true),
            ..RunOptions::default()
        },
    )?;
    assert_eq!(
        fixture("application_renderexception3decorated.txt"),
        tester.get_display(true)?,
        "->renderException() renders a pretty exceptions with previous exceptions"
    );

    tester.run(
        command("foo3:bar"),
        RunOptions {
            decorated: Some(true),
            capture_stderr_separately: true,
            ..RunOptions::default()
        },
    )?;
    assert_eq!(
        fixture("application_renderexception3decorated.txt"),
        tester.get_error_output(true)?,
        "->renderException() renders a pretty exceptions with previous exceptions"
    );

    putenv("COLUMNS", Some("32"));
    let mut tester = ApplicationTester::new(application());

    tester.run(command("foo"), undecorated)?;
    assert_eq!(
        fixture("application_renderexception4.txt"),
        tester.get_error_output(true)?,
        "->renderException() wraps messages when they are bigger than the terminal"
    );
    putenv("COLUMNS", Some("120"));
    Ok(())
}

#[test]
fn testRenderExceptionWithDoubleWidthCharacters() -> R {
    let options = |decorated| RunOptions {
        decorated: Some(decorated),
        capture_stderr_separately: true,
        ..RunOptions::default()
    };
    let mut application = application();
    putenv("COLUMNS", Some("120"));
    register(&mut application, "foo", |_, _| {
        Err(thrown("Exception", "エラーメッセージ", 0, line!()))
    })?;
    let mut tester = ApplicationTester::new(application);

    tester.run(command("foo"), options(false))?;
    assert!(
        matches_format(
            &fixture("application_renderexception_doublewidth1.txt"),
            &tester.get_error_output(true)?
        ),
        "->renderException() renders a pretty exceptions with previous exceptions"
    );

    tester.run(command("foo"), options(true))?;
    assert!(
        matches_format(
            &fixture("application_renderexception_doublewidth1decorated.txt"),
            &tester.get_error_output(true)?
        ),
        "->renderException() renders a pretty exceptions with previous exceptions"
    );

    let mut application = self::application();
    putenv("COLUMNS", Some("32"));
    register(&mut application, "foo", |_, _| {
        Err(thrown(
            "Exception",
            "コマンドの実行中にエラーが発生しました。",
            0,
            line!(),
        ))
    })?;
    let mut tester = ApplicationTester::new(application);
    tester.run(command("foo"), options(false))?;
    assert!(
        matches_format(
            &fixture("application_renderexception_doublewidth2.txt"),
            &tester.get_error_output(true)?
        ),
        "->renderException() wraps messages when they are bigger than the terminal"
    );
    putenv("COLUMNS", Some("120"));
    Ok(())
}

#[test]
fn testRenderExceptionEscapesLines() -> R {
    let mut application = application();
    putenv("COLUMNS", Some("22"));
    register(&mut application, "foo", |_, _| {
        Err(thrown(
            "Exception",
            "dont break here <info>!</info>",
            0,
            line!(),
        ))
    })?;
    let mut tester = ApplicationTester::new(application);

    tester.run(
        command("foo"),
        RunOptions {
            decorated: Some(false),
            ..RunOptions::default()
        },
    )?;
    assert!(
        matches_format(
            &fixture("application_renderexception_escapeslines.txt"),
            &tester.get_display(true)?
        ),
        "->renderException() escapes lines containing formatting"
    );
    putenv("COLUMNS", Some("120"));
    Ok(())
}

#[test]
fn testRenderExceptionLineBreaks() -> R {
    // MockableAppliationWithTerminalWidth: a terminal 120 columns wide
    putenv("COLUMNS", Some("120"));
    let mut application = application();
    register(&mut application, "foo", |_, _| {
        Err(thrown(
            "InvalidArgumentException",
            "\n\nline 1 with extra spaces        \nline 2\n\nline 4\n",
            0,
            line!(),
        ))
    })?;
    let mut tester = ApplicationTester::new(application);

    tester.run(
        command("foo"),
        RunOptions {
            decorated: Some(false),
            ..RunOptions::default()
        },
    )?;
    assert!(
        matches_format(
            &fixture("application_renderexception_linebreaks.txt"),
            &tester.get_display(true)?
        ),
        "->renderException() keep multiple line breaks"
    );
    Ok(())
}

#[rstest]
#[case::words_crossing_the_width(
    "The value \"bogus\" is not valid for the \"status\" option.",
    &[
        "                                ",
        "  The value \"bogus\" is not      ",
        "  valid for the \"status\"        ",
        "  option.                       ",
        "                                ",
    ]
)]
#[case::word_longer_than_the_width(
    "Cannot read /a/very/long/path/to/some/file.yaml now",
    &[
        "                                ",
        "  Cannot read                   ",
        "  /a/very/long/path/to/some/fi  ",
        "  le.yaml now                   ",
        "                                ",
    ]
)]
#[case::spaces_around_the_breaks(
    "Errors:                              \n  The value \"bogus\" is not      valid",
    &[
        "                                ",
        "  Errors:                       ",
        "    The value \"bogus\" is not    ",
        "  valid                         ",
        "                                ",
    ]
)]
#[case::wide_characters(
    "The file 設定ファイル.yaml cannot be read",
    &[
        "                                ",
        "  The file 設定ファイル.yaml    ",
        "  cannot be read                ",
        "                                ",
    ]
)]
fn testRenderExceptionWrapsLinesOnWordBoundaries(
    #[case] message: &'static str,
    #[case] expected_block: &[&str],
) -> R {
    let mut application = application();
    putenv("COLUMNS", Some("33"));
    register(&mut application, "foo", move |_, _| {
        Err(thrown("Exception", message, 0, line!()))
    })?;
    let mut tester = ApplicationTester::new(application);

    tester.run(
        command("foo"),
        RunOptions {
            decorated: Some(false),
            capture_stderr_separately: true,
            ..RunOptions::default()
        },
    )?;
    putenv("COLUMNS", Some("120"));
    let error_output = tester.get_error_output(true)?;
    let expected = format!(
        "\nIn ApplicationTest.php line %d:\n{}\n\nfoo\n\n",
        expected_block.join("\n")
    );
    assert!(matches_format(&expected, &error_output), "{error_output}");
    Ok(())
}

/// The text without its SGR sequences, each run of white space a space.
fn plain_words(text: &str) -> String {
    let mut plain = String::new();
    for (i, part) in text.split("\x1b[").enumerate() {
        plain.push_str(if i == 0 {
            part
        } else {
            part.split_once('m').map_or("", |(_, rest)| rest)
        });
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[rstest]
#[case(None, "composer", false, 160)]
#[case(Some(""), "composer", false, 160)]
#[case(Some("symfony"), "symfony composer", false, 160)]
#[case(Some("symfony"), "symfony composer", true, 160)]
#[case(Some("symfony-local"), "symfony-local composer", false, 160)]
#[case(Some("symfony-local"), "symfony-local composer", true, 160)]
#[case(Some("0"), "0 composer", false, 160)]
#[case(Some("symfony"), "symfony composer", false, 32)]
#[case(Some("symfony"), "symfony composer", true, 32)]
fn testRenderExceptionAdaptsComposerSuggestions(
    #[case] binary: Option<&str>,
    #[case] composer: &str,
    #[case] decorated: bool,
    #[case] width: usize,
) -> R {
    const NAME: &str = "SYMFONY_CLI_BINARY_NAME";
    const MESSAGE: &str = "Try running \"composer require symfony/http-client\". Already suggested: \"symfony composer require symfony/yaml\".";
    const PREVIOUS: &str = "Try running \"composer require symfony/cache\".";

    // #[BackupGlobals(true)]
    let backup = server(NAME);
    set_server(NAME, binary);
    putenv("COLUMNS", Some(&width.to_string()));
    let previous = thrown("RuntimeException", PREVIOUS, 0, line!());
    let exception = ConsoleError::thrown_at(
        "RuntimeException",
        MESSAGE,
        0,
        Some(previous.clone()),
        Some((TEST_FILE, i64::from(line!()))),
    );
    let mut output = BufferedOutput::new(Some(VERBOSITY_NORMAL), decorated, None);

    Application::default().render_throwable(&exception, &mut output)?;
    set_server(NAME, backup.as_deref());
    putenv("COLUMNS", Some("120"));

    let display = plain_words(&output.fetch());
    for text in [
        format!("Try running \"{composer} require symfony/http-client\"."),
        format!("Try running \"{composer} require symfony/cache\"."),
        "Already suggested: \"symfony composer require symfony/yaml\".".to_owned(),
    ] {
        assert!(display.contains(&text), "{text} in {display}");
    }
    assert_eq!(MESSAGE, exception.message());
    assert_eq!(PREVIOUS, previous.message());
    Ok(())
}

#[test]
fn testRenderExceptionEscapesLinesOfSynopsis() -> R {
    let mut application = application();
    register(&mut application, "foo", |_, _| {
        Err(thrown("Exception", "some exception", 0, line!()))
    })?
    .lock()
    .add_argument("info", None, "", Value::Null, SuggestedValues::None)?;
    let mut tester = ApplicationTester::new(application);

    tester.run(
        command("foo"),
        RunOptions {
            decorated: Some(false),
            ..RunOptions::default()
        },
    )?;
    let display = tester.get_display(true)?;
    assert!(
        matches_format(
            &fixture("application_rendersynopsis_escapesline.txt"),
            &display
        ),
        "->renderException() escapes lines containing formatting of synopsis: {display:?}"
    );
    Ok(())
}

/// `run()` with `doRun()` mocked to throw `$exception`.
fn run_with_failing_do_run(exception: ConsoleError) -> Result<i64, ConsoleError> {
    let mut application = application();
    let mut input = Input::array(PhpArray::new(), None)?;
    application.run_using(
        &mut input,
        &mut NullOutput::new(),
        Box::new(move |_, _, _| Err(exception)),
    )
}

#[test]
fn testRunReturnsIntegerExitCode() -> R {
    let exit_code = run_with_failing_do_run(thrown("Exception", "", 4, line!()))?;

    assert_eq!(
        4, exit_code,
        "->run() returns integer exit code extracted from raised exception"
    );
    Ok(())
}

#[test]
fn testRunDispatchesIntegerExitCode() -> R {
    let passed_right_value = Arc::new(Mutex::new(false));

    // We can assume here that some other test asserts that the event is dispatched at all
    let dispatcher = EventDispatcher::new();
    let passed = Arc::clone(&passed_right_value);
    add_listener(
        &dispatcher,
        "console.terminate",
        listener(move |event| {
            let event = event
                .downcast_mut::<ConsoleTerminateEvent>()
                .expect("terminate event");
            *passed.lock().unwrap() = 4 == event.get_exit_code();
            Ok(())
        }),
    );

    let mut application = application();
    application.set_dispatcher(Arc::new(dispatcher));
    register(&mut application, "test", |_, _| {
        Err(thrown("Exception", "", 4, line!()))
    })?;

    let mut tester = ApplicationTester::new(application);
    tester.run(command("test"), RunOptions::default())?;

    assert!(
        *passed_right_value.lock().unwrap(),
        "-> exit code 4 was passed in the console.terminate event"
    );
    Ok(())
}

#[test]
fn testRunReturnsExitCodeOneForExceptionCodeZero() -> R {
    let exit_code = run_with_failing_do_run(thrown("Exception", "", 0, line!()))?;

    assert_eq!(
        1, exit_code,
        "->run() returns exit code 1 when exception code is 0"
    );
    Ok(())
}

#[test]
fn testRunDispatchesExitCodeOneForExceptionCodeZero() -> R {
    let passed_right_value = Arc::new(Mutex::new(false));

    // We can assume here that some other test asserts that the event is dispatched at all
    let dispatcher = EventDispatcher::new();
    let passed = Arc::clone(&passed_right_value);
    add_listener(
        &dispatcher,
        "console.terminate",
        listener(move |event| {
            let event = event
                .downcast_mut::<ConsoleTerminateEvent>()
                .expect("terminate event");
            *passed.lock().unwrap() = 1 == event.get_exit_code();
            Ok(())
        }),
    );

    let mut application = application();
    application.set_dispatcher(Arc::new(dispatcher));
    register(&mut application, "test", |_, _| {
        Err(thrown("Exception", "", 0, line!()))
    })?;

    let mut tester = ApplicationTester::new(application);
    tester.run(command("test"), RunOptions::default())?;

    assert!(
        *passed_right_value.lock().unwrap(),
        "-> exit code 1 was passed in the console.terminate event"
    );
    Ok(())
}

#[test]
fn testRunReturnsExitCodeOneForNegativeExceptionCode() -> R {
    for exception_code in [-1, -32000] {
        let exit_code = run_with_failing_do_run(thrown("Exception", "", exception_code, line!()))?;

        assert_eq!(
            1, exit_code,
            "->run() returns exit code 1 when exception code is {exception_code}"
        );
    }
    Ok(())
}

#[test]
fn testAddingOptionWithDuplicateShortcut() -> R {
    let dispatcher = EventDispatcher::new();
    let mut application = application();
    application.set_catch_exceptions(false);
    application.set_dispatcher(Arc::new(dispatcher));

    application.with_definition(|definition| {
        definition.add_option(InputOption::new(
            "--env",
            Shortcut::One("-e"),
            Some(input_option::VALUE_REQUIRED),
            "Environment",
            Value::Null,
            SuggestedValues::None,
        )?)
    })?;

    let foo = register(&mut application, "foo", |_, _| Ok(0))?;
    {
        let mut foo = foo.lock();
        foo.set_aliases(["f"])?;
        foo.set_definition_items(vec![
            InputOption::new(
                "survey",
                Shortcut::One("e"),
                Some(input_option::VALUE_REQUIRED),
                "My option with a shortcut.",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
    }

    let mut input = Input::array(command("foo"), None)?;
    let error = application
        .run(&mut input, &mut NullOutput::new())
        .expect_err("a LogicException");
    assert!(matches!(error, ConsoleError::Logic(_)));
    assert_eq!(
        "An option with shortcut \"e\" already exists.",
        error.message()
    );
    Ok(())
}

#[test]
fn testAddingAlreadySetDefinitionElementData() -> R {
    let definitions: [fn() -> Result<Item, ConsoleError>; 3] = [
        || {
            Ok(InputArgument::new(
                "command",
                Some(input_argument::REQUIRED),
                "",
                Value::Null,
                SuggestedValues::None,
            )?
            .into())
        },
        || {
            Ok(InputOption::new(
                "quiet",
                Shortcut::One(""),
                Some(input_option::VALUE_NONE),
                "",
                Value::Null,
                SuggestedValues::None,
            )?
            .into())
        },
        || {
            Ok(InputOption::new(
                "query",
                Shortcut::One("q"),
                Some(input_option::VALUE_NONE),
                "",
                Value::Null,
                SuggestedValues::None,
            )?
            .into())
        },
    ];
    for def in definitions {
        let mut application = application();
        application.set_catch_exceptions(false);
        let foo = register(&mut application, "foo", |_, _| Ok(0))?;
        foo.lock().set_definition_items(vec![def()?])?;

        let mut input = Input::array(command("foo"), None)?;
        let error = application
            .run(&mut input, &mut NullOutput::new())
            .expect_err("a LogicException");
        assert!(matches!(error, ConsoleError::Logic(_)), "{error:?}");
    }
    Ok(())
}

#[test]
fn testRunWithDispatcher() -> R {
    let mut application = application();
    application.set_dispatcher(get_dispatcher(false));

    register(&mut application, "foo", |_, output| {
        output.write("foo.")?;

        Ok(0)
    })?;

    let mut tester = ApplicationTester::new(application);
    tester.run(command("foo"), RunOptions::default())?;
    assert_eq!("before.foo.after.\n", tester.get_display(false)?);
    Ok(())
}

#[test]
fn testRunWithExceptionAndDispatcher() -> R {
    let mut application = application();
    application.set_dispatcher(get_dispatcher(false));
    application.set_catch_exceptions(false);

    register(&mut application, "foo", |_, _| {
        Err(thrown("RuntimeException", "foo", 0, line!()))
    })?;

    let mut tester = ApplicationTester::new(application);

    let error = tester
        .run(command("foo"), RunOptions::default())
        .expect_err("a LogicException");
    assert_eq!("LogicException", error.class());
    assert!(error.message().contains("error"));
    Ok(())
}

#[test]
fn testRunDispatchesAllEventsWithException() -> R {
    let mut application = application();
    application.set_dispatcher(get_dispatcher(false));

    register(&mut application, "foo", |_, output| {
        output.write("foo.")?;

        Err(thrown("RuntimeException", "foo", 0, line!()))
    })?;

    let mut tester = ApplicationTester::new(application);
    tester.run(command("foo"), RunOptions::default())?;
    assert!(
        tester
            .get_display(false)?
            .contains("before.foo.error.after.")
    );
    Ok(())
}

#[test]
fn testRunDispatchesAllEventsWithExceptionInListener() -> R {
    let dispatcher = get_dispatcher(false);
    add_listener(
        &dispatcher,
        "console.command",
        listener(|_| Err(Box::new(thrown("RuntimeException", "foo", 0, line!())))),
    );

    let mut application = application();
    application.set_dispatcher(dispatcher);

    register(&mut application, "foo", |_, output| {
        output.write("foo.")?;

        Ok(0)
    })?;

    let mut tester = ApplicationTester::new(application);
    tester.run(command("foo"), RunOptions::default())?;
    assert!(tester.get_display(false)?.contains("before.error.after."));
    Ok(())
}

#[test]
fn testRunWithError() -> R {
    let mut application = application();
    application.set_catch_exceptions(false);

    register(&mut application, "dym", |_, output| {
        output.write("dym.")?;

        Err(thrown("Error", "dymerr", 0, line!()))
    })?;

    let mut tester = ApplicationTester::new(application);

    match tester.run(command("dym"), RunOptions::default()) {
        Err(e) => {
            assert!(e.is_error());
            assert_eq!("dymerr", e.message());
        }
        Ok(_) => panic!("Error expected."),
    }
    Ok(())
}

#[test]
fn testRunAllowsErrorListenersToSilenceTheException() -> R {
    let dispatcher = get_dispatcher(false);
    add_listener(
        &dispatcher,
        "console.error",
        listener(|event| {
            let event = event
                .downcast_mut::<ConsoleErrorEvent>()
                .expect("error event");
            event.get_output().write("silenced.")?;

            event.set_exit_code(0);
            Ok(())
        }),
    );

    add_listener(
        &dispatcher,
        "console.command",
        listener(|_| Err(Box::new(thrown("RuntimeException", "foo", 0, line!())))),
    );

    let mut application = application();
    application.set_dispatcher(dispatcher);

    register(&mut application, "foo", |_, output| {
        output.write("foo.")?;

        Ok(0)
    })?;

    let mut tester = ApplicationTester::new(application);
    tester.run(command("foo"), RunOptions::default())?;
    assert!(
        tester
            .get_display(false)?
            .contains("before.error.silenced.after.")
    );
    assert_eq!(RETURN_CODE_DISABLED, tester.get_status_code()?);
    Ok(())
}

#[test]
fn testConsoleErrorEventIsTriggeredOnCommandNotFound() -> R {
    let dispatcher = EventDispatcher::new();
    add_listener(
        &dispatcher,
        "console.error",
        listener(|event| {
            let event = event
                .downcast_mut::<ConsoleErrorEvent>()
                .expect("error event");
            assert!(event.get_command().is_none());
            assert!(matches!(
                event.get_error(),
                ConsoleError::CommandNotFound(..)
            ));
            event.get_output().write("silenced command not found")?;
            Ok(())
        }),
    );

    let mut application = application();
    application.set_dispatcher(Arc::new(dispatcher));

    let mut tester = ApplicationTester::new(application);
    tester.run(command("unknown"), RunOptions::default())?;
    assert!(
        tester
            .get_display(false)?
            .contains("silenced command not found")
    );
    assert_eq!(1, tester.get_status_code()?);
    Ok(())
}

#[test]
fn testErrorIsRethrownIfNotHandledByConsoleErrorEvent() -> R {
    let mut application = application();
    application.set_catch_exceptions(false);
    application.set_dispatcher(Arc::new(EventDispatcher::new()));

    register(&mut application, "dym", |_, _| {
        Err(thrown("Error", "Something went wrong.", 0, line!()))
    })?;

    let mut tester = ApplicationTester::new(application);

    match tester.run(command("dym"), RunOptions::default()) {
        Err(e) => {
            assert!(e.is_error());
            assert_eq!("Something went wrong.", e.message());
        }
        Ok(_) => panic!("->run() should rethrow PHP errors if not handled via ConsoleErrorEvent."),
    }
    Ok(())
}

#[test]
fn testErrorIsRethrownIfNotHandledByConsoleErrorEventWithCatchingEnabled() -> R {
    let mut application = application();
    application.set_dispatcher(Arc::new(EventDispatcher::new()));

    register(&mut application, "dym", |_, _| {
        Err(thrown("Error", "Something went wrong.", 0, line!()))
    })?;

    let mut tester = ApplicationTester::new(application);

    match tester.run(command("dym"), RunOptions::default()) {
        Err(e) => {
            assert!(e.is_error());
            assert_eq!("Something went wrong.", e.message());
        }
        Ok(_) => panic!("->run() should rethrow PHP errors if not handled via ConsoleErrorEvent."),
    }
    Ok(())
}

#[test]
fn testRunWithErrorAndDispatcher() -> R {
    let mut application = application();
    application.set_dispatcher(get_dispatcher(false));
    application.set_catch_exceptions(false);

    register(&mut application, "dym", |_, output| {
        output.write("dym.")?;

        Err(thrown("Error", "dymerr", 0, line!()))
    })?;

    let mut tester = ApplicationTester::new(application);

    let error = tester
        .run(command("dym"), RunOptions::default())
        .expect_err("a LogicException");
    assert_eq!("LogicException", error.class());
    assert!(error.message().contains("error"));
    Ok(())
}

#[test]
fn testRunDispatchesAllEventsWithError() -> R {
    let mut application = application();
    application.set_dispatcher(get_dispatcher(false));

    register(&mut application, "dym", |_, output| {
        output.write("dym.")?;

        Err(thrown("Error", "dymerr", 0, line!()))
    })?;

    let mut tester = ApplicationTester::new(application);
    tester.run(command("dym"), RunOptions::default())?;
    assert!(
        tester
            .get_display(false)?
            .contains("before.dym.error.after."),
        "The PHP error did not dispatch events"
    );
    Ok(())
}

#[test]
fn testRunWithErrorFailingStatusCode() -> R {
    let mut application = application();
    application.set_dispatcher(get_dispatcher(false));

    register(&mut application, "dus", |_, output| {
        output.write("dus.")?;

        Err(thrown("Error", "duserr", 0, line!()))
    })?;

    let mut tester = ApplicationTester::new(application);
    tester.run(command("dus"), RunOptions::default())?;
    assert_eq!(1, tester.get_status_code()?, "Status code should be 1");
    Ok(())
}

#[test]
fn testRunWithDispatcherSkippingCommand() -> R {
    let mut application = application();
    application.set_dispatcher(get_dispatcher(true));

    register(&mut application, "foo", |_, output| {
        output.write("foo.")?;

        Ok(0)
    })?;

    let mut tester = ApplicationTester::new(application);
    let exit_code = tester.run(command("foo"), RunOptions::default())?;
    assert!(tester.get_display(false)?.contains("before.after."));
    assert_eq!(RETURN_CODE_DISABLED, exit_code);
    Ok(())
}

#[test]
fn testRunWithDispatcherAccessingInputOptions() -> R {
    let values: Arc<Mutex<(Value, Value)>> = Arc::default();

    let dispatcher = get_dispatcher(false);
    let seen = Arc::clone(&values);
    add_listener(
        &dispatcher,
        "console.command",
        listener(move |event| {
            let event = event
                .downcast_mut::<ConsoleCommandEvent>()
                .expect("command event");
            let input = event.get_input();

            *seen.lock().unwrap() = (
                input.get_option("no-interaction")?,
                input.get_option("quiet")?,
            );
            Ok(())
        }),
    );

    let mut application = application();
    application.set_dispatcher(dispatcher);

    register(&mut application, "foo", |_, output| {
        output.write("foo.")?;

        Ok(0)
    })?;

    let mut tester = ApplicationTester::new(application);
    tester.run(
        input(&[("command", "foo".into()), ("--no-interaction", true.into())]),
        RunOptions::default(),
    )?;

    let (no_interaction_value, quiet_value) = values.lock().unwrap().clone();
    assert!(matches!(no_interaction_value, Value::Bool(true)));
    assert!(matches!(quiet_value, Value::Bool(false)));
    Ok(())
}

#[test]
fn testRunWithDispatcherAddingInputOptions() -> R {
    let extra_value: Arc<Mutex<Value>> = Arc::default();

    let dispatcher = get_dispatcher(false);
    let seen = Arc::clone(&extra_value);
    add_listener(
        &dispatcher,
        "console.command",
        listener(move |event| {
            let event = event
                .downcast_mut::<ConsoleCommandEvent>()
                .expect("command event");
            let definition = {
                let mut command = event.get_command().expect("a command").lock();
                command.add_option(
                    "extra",
                    Shortcut::None,
                    Some(input_option::VALUE_REQUIRED),
                    "",
                    Value::Null,
                    SuggestedValues::None,
                )?;
                command.get_definition().clone()
            };
            let input = event.get_input();
            input.bind(definition)?;

            *seen.lock().unwrap() = input.get_option("extra")?;
            Ok(())
        }),
    );

    let mut application = application();
    application.set_dispatcher(dispatcher);

    register(&mut application, "foo", |_, output| {
        output.write("foo.")?;

        Ok(0)
    })?;

    let mut tester = ApplicationTester::new(application);
    tester.run(
        input(&[
            ("command", "foo".into()),
            ("--extra", "some test value".into()),
        ]),
        RunOptions::default(),
    )?;

    assert_eq!(Value::from("some test value"), *extra_value.lock().unwrap());
    Ok(())
}

#[test]
fn testThrowingErrorListener() -> R {
    let dispatcher = get_dispatcher(false);
    add_listener(
        &dispatcher,
        "console.error",
        listener(|_| Err(Box::new(thrown("RuntimeException", "foo", 0, line!())))),
    );

    add_listener(
        &dispatcher,
        "console.command",
        listener(|_| Err(Box::new(thrown("RuntimeException", "bar", 0, line!())))),
    );

    let mut application = application();
    application.set_dispatcher(dispatcher);
    application.set_catch_exceptions(false);

    register(&mut application, "foo", |_, output| {
        output.write("foo.")?;

        Ok(0)
    })?;

    let mut tester = ApplicationTester::new(application);

    let error = tester
        .run(command("foo"), RunOptions::default())
        .expect_err("a RuntimeException");
    assert_eq!("RuntimeException", error.class());
    assert!(error.message().contains("foo"));
    Ok(())
}

/// The stub of `testRunWithFindError()`: `getNames()` throws.
struct FailingNames;

impl CommandLoaderInterface for FailingNames {
    fn get(&self, name: &str) -> Result<SharedCommand, ConsoleError> {
        Err(ConsoleError::CommandNotFound(name.to_owned(), Vec::new()))
    }

    fn has(&self, _: &str) -> Result<bool, ConsoleError> {
        Ok(false)
    }

    fn get_names(&self) -> Result<Vec<String>, ConsoleError> {
        Err(thrown("Error", "Find exception", 0, line!()))
    }
}

#[test]
fn testRunWithFindError() {
    let mut application = application();
    application.set_catch_exceptions(false);

    // Throws an exception when find fails
    application.set_command_loader(Arc::new(FailingNames));

    // The exception should not be ignored
    let mut tester = ApplicationTester::new(application);

    let error = tester
        .run(command("foo"), RunOptions::default())
        .expect_err("an Error");
    assert!(error.is_error());
    assert!(error.message().contains("Find exception"));
}

#[test]
fn testVerboseValueNotBreakArguments() -> R {
    let mut application = application();
    application.set_catch_exceptions(false);
    application.add_command(foo())?;

    let mut output = StreamOutput::new(Vec::new(), false, VERBOSITY_NORMAL, None, None);

    let mut input = Input::argv(&["cli.php", "-v", "foo:bar"], None)?;
    application.run(&mut input, &mut output)?;

    let mut input = Input::argv(&["cli.php", "--verbose", "foo:bar"], None)?;
    application.run(&mut input, &mut output)?;
    Ok(())
}

/// A command that writes `$_SERVER['SHELL_VERBOSITY']`.
fn write_shell_verbosity(
    _: &mut Input,
    output: &mut dyn OutputInterface,
) -> Result<i64, ConsoleError> {
    output.write(&format!(
        "SHELL_VERBOSITY: {}",
        server("SHELL_VERBOSITY").unwrap_or_default()
    ))?;

    Ok(0)
}

/// `$_ENV['SHELL_VERBOSITY'] ?? null`.
fn env_shell_verbosity() -> Option<String> {
    php2rs_rustfony_console::env::env("SHELL_VERBOSITY")
}

#[test]
fn testShellVerbosityIsRestoredAfterCommandExecutionWithInitialValue() -> R {
    // Set initial SHELL_VERBOSITY
    putenv("SHELL_VERBOSITY", Some("-2"));
    set_env("SHELL_VERBOSITY", Some("-2"));
    set_server("SHELL_VERBOSITY", Some("-2"));

    let mut application = application();
    register(&mut application, "foo", write_shell_verbosity)?;

    let mut input = Input::array(
        input(&[("command", "foo".into()), ("--verbose", 3.into())]),
        None,
    )?;
    let mut output = BufferedOutput::new(None, false, None);

    application.run(&mut input, &mut output)?;

    assert_eq!("SHELL_VERBOSITY: 3", output.fetch());
    assert_eq!(Some("-2"), getenv("SHELL_VERBOSITY").as_deref());
    assert_eq!(Some("-2"), env_shell_verbosity().as_deref());
    assert_eq!(Some("-2"), server("SHELL_VERBOSITY").as_deref());

    // Clean up for other tests
    putenv("SHELL_VERBOSITY", None);
    set_env("SHELL_VERBOSITY", None);
    set_server("SHELL_VERBOSITY", None);
    Ok(())
}

#[test]
fn testShellVerbosityIsRemovedAfterCommandExecutionWhenNotSetInitially() -> R {
    // Ensure SHELL_VERBOSITY is not set initially
    putenv("SHELL_VERBOSITY", None);
    set_env("SHELL_VERBOSITY", None);
    set_server("SHELL_VERBOSITY", None);

    let mut application = application();
    register(&mut application, "foo", write_shell_verbosity)?;

    let mut input = Input::array(
        input(&[("command", "foo".into()), ("--verbose", 3.into())]),
        None,
    )?;
    let mut output = BufferedOutput::new(None, false, None);

    application.run(&mut input, &mut output)?;

    assert_eq!("SHELL_VERBOSITY: 3", output.fetch());
    assert_eq!(None, getenv("SHELL_VERBOSITY"));
    assert_eq!(None, env_shell_verbosity());
    assert_eq!(None, server("SHELL_VERBOSITY"));
    Ok(())
}

#[test]
fn testShellVerbosityDoesNotLeakBetweenCommandExecutions() -> R {
    // Ensure no initial SHELL_VERBOSITY
    putenv("SHELL_VERBOSITY", None);
    set_env("SHELL_VERBOSITY", None);
    set_server("SHELL_VERBOSITY", None);

    let mut application = application();
    register(&mut application, "verbose-cmd", write_shell_verbosity)?;
    register(&mut application, "normal-cmd", write_shell_verbosity)?;

    let mut output = BufferedOutput::new(None, false, None);

    let mut input = Input::array(
        input(&[
            ("command", "verbose-cmd".into()),
            ("--verbose", true.into()),
        ]),
        None,
    )?;
    application.run(&mut input, &mut output)?;

    assert_eq!(
        "SHELL_VERBOSITY: 1",
        output.fetch(),
        "SHELL_VERBOSITY should be set to 1 for verbose command"
    );
    assert_eq!(
        None,
        getenv("SHELL_VERBOSITY"),
        "SHELL_VERBOSITY should not be set after first command"
    );

    let mut input = Input::array(command("normal-cmd"), None)?;
    application.run(&mut input, &mut output)?;

    assert_eq!(
        "SHELL_VERBOSITY: 0",
        output.fetch(),
        "SHELL_VERBOSITY should not leak to second command"
    );
    assert_eq!(
        None,
        getenv("SHELL_VERBOSITY"),
        "SHELL_VERBOSITY should not leak to second command"
    );
    assert_eq!(None, env_shell_verbosity());
    assert_eq!(None, server("SHELL_VERBOSITY"));
    Ok(())
}

fn factory(create: fn() -> Command) -> CommandFactory {
    Arc::new(move || Ok(SharedCommand::new(create())))
}

#[test]
fn testHasGetWithCommandLoader() -> R {
    let mut application = Application::default();
    assert!(
        application.has("list")?,
        "->has() returns true if a named command is registered"
    );
    assert!(
        !application.has("afoobar")?,
        "->has() returns false if a named command is not registered"
    );

    let foo = application.add_command(foo())?.expect("added");
    assert!(
        application.has("afoobar")?,
        "->has() returns true if an alias is registered"
    );
    assert!(
        foo.ptr_eq(&application.get("foo:bar")?),
        "->get() returns a command by name"
    );
    assert!(
        foo.ptr_eq(&application.get("afoobar")?),
        "->get() returns a command by alias"
    );

    application.set_command_loader(Arc::new(FactoryCommandLoader::new(vec![(
        "foo:bar1".to_owned(),
        factory(foo1),
    )])));

    assert!(
        application.has("afoobar")?,
        "->has() returns true if an instance is registered for an alias even with command loader"
    );
    assert!(
        foo.ptr_eq(&application.get("foo:bar")?),
        "->get() returns an instance by name even with command loader"
    );
    assert!(
        foo.ptr_eq(&application.get("afoobar")?),
        "->get() returns an instance by alias even with command loader"
    );
    assert!(
        application.has("foo:bar1")?,
        "->has() returns true for commands registered in the loader"
    );
    let foo1 = application.get("foo:bar1")?;
    assert_eq!(
        "Foo1Command",
        foo1.lock().class(),
        "->get() returns a command by name from the command loader"
    );
    assert!(
        application.has("afoobar1")?,
        "->has() returns true for commands registered in the loader"
    );
    assert!(
        foo1.ptr_eq(&application.get("afoobar1")?),
        "->get() returns a command by name from the command loader"
    );
    Ok(())
}

#[test]
fn testAllWithCommandLoader() -> R {
    let mut application = Application::default();
    let commands = application.all(None)?;
    let help = &commands.iter().find(|(n, _)| n == "help").expect("help").1;
    assert!(
        help.lock().handler::<HelpCommand>().is_some(),
        "->all() returns the registered commands"
    );

    application.add_command(foo())?;
    let commands = application.all(Some("foo"))?;
    assert_eq!(
        1,
        commands.len(),
        "->all() takes a namespace as its first argument"
    );

    application.set_command_loader(Arc::new(FactoryCommandLoader::new(vec![(
        "foo:bar1".to_owned(),
        factory(foo1),
    )])));
    let commands = application.all(Some("foo"))?;
    assert_eq!(
        2,
        commands.len(),
        "->all() takes a namespace as its first argument"
    );
    let class = |name: &str| {
        commands
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, c)| c.lock().class().to_owned())
    };
    assert_eq!(
        Some("FooCommand".to_owned()),
        class("foo:bar"),
        "->all() returns the registered commands"
    );
    assert_eq!(
        Some("Foo1Command".to_owned()),
        class("foo:bar1"),
        "->all() returns the registered commands"
    );
    Ok(())
}

#[test]
fn testFindWithCommandLoader() -> R {
    let mut application = Application::default();
    application.set_command_loader(Arc::new(FactoryCommandLoader::new(vec![(
        "foo:bar".to_owned(),
        factory(foo),
    )])));

    let class = |command: SharedCommand| command.lock().class().to_owned();
    assert_eq!(
        "FooCommand",
        class(application.find("foo:bar")?),
        "->find() returns a command if its name exists"
    );
    assert!(
        application
            .find("h")?
            .lock()
            .handler::<HelpCommand>()
            .is_some(),
        "->find() returns a command if its name exists"
    );
    assert_eq!(
        "FooCommand",
        class(application.find("f:bar")?),
        "->find() returns a command if the abbreviation for the namespace exists"
    );
    assert_eq!(
        "FooCommand",
        class(application.find("f:b")?),
        "->find() returns a command if the abbreviation for the namespace and the command name exist"
    );
    assert_eq!(
        "FooCommand",
        class(application.find("a")?),
        "->find() returns a command if the abbreviation exists for an alias"
    );
    Ok(())
}

#[test]
fn testCommandNameMismatchWithCommandLoaderKeyThrows() {
    let mut app = Application::default();
    let loader = FactoryCommandLoader::new(vec![(
        "test".to_owned(),
        Arc::new(|| {
            Ok(SharedCommand::new(Command::new(
                Some("test-command"),
                None,
            )?))
        }) as CommandFactory,
    )]);

    app.set_command_loader(Arc::new(loader));

    let error = app.get("test").expect_err("a CommandNotFoundException");
    assert!(matches!(error, ConsoleError::CommandNotFound(..)));
    assert_eq!(
        "The \"test\" command cannot be found because it is registered under multiple names. Make sure you don't set a different name via constructor or \"setName()\".",
        error.message()
    );
}

#[test]
fn testFindAlternativesDoesNotLoadSameNamespaceCommandsOnExactMatch() -> R {
    let mut application = application();

    let loaded: Arc<Mutex<Vec<&'static str>>> = Arc::default();

    let (foo_bar, foo) = (Arc::clone(&loaded), Arc::clone(&loaded));
    application.set_command_loader(Arc::new(FactoryCommandLoader::new(vec![
        (
            "foo:bar".to_owned(),
            Arc::new(move || {
                foo_bar.lock().unwrap().push("foo:bar");

                let mut command = Command::new(Some("foo:bar"), None)?;
                command.set_code(Code::closure(|_, _| Ok(0)));
                Ok(SharedCommand::new(command))
            }) as CommandFactory,
        ),
        (
            "foo".to_owned(),
            Arc::new(move || {
                foo.lock().unwrap().push("foo");

                let mut command = Command::new(Some("foo"), None)?;
                command.set_code(Code::closure(|_, _| Ok(0)));
                Ok(SharedCommand::new(command))
            }) as CommandFactory,
        ),
    ])));

    let mut input = Input::array(command("foo"), None)?;
    application.run(&mut input, &mut NullOutput::new())?;

    assert_eq!(vec!["foo"], *loaded.lock().unwrap());
    Ok(())
}

#[test]
fn testCanRunAlternativeCommandName() -> R {
    let mut application = Application::default();
    application.add_command(foo_without_alias())?;
    application.set_auto_exit(false);
    let mut tester = ApplicationTester::new(application);
    tester.set_inputs(["y"]);
    tester.run(
        command("foos"),
        RunOptions {
            decorated: Some(false),
            ..RunOptions::default()
        },
    )?;
    let display = tester.get_display(true)?;
    let display = display.trim();
    assert!(display.contains("Command \"foos\" is not defined"));
    assert!(display.contains("Do you want to run \"foo\" instead?  (yes/no) [no]:"));
    assert!(display.contains("called"));
    Ok(())
}

#[test]
fn testDontRunAlternativeCommandName() -> R {
    let mut application = Application::default();
    application.add_command(foo_without_alias())?;
    application.set_auto_exit(false);
    let mut tester = ApplicationTester::new(application);
    tester.set_inputs(["n"]);
    let exit_code = tester.run(
        command("foos"),
        RunOptions {
            decorated: Some(false),
            ..RunOptions::default()
        },
    )?;
    assert_eq!(1, exit_code);
    let display = tester.get_display(true)?;
    let display = display.trim();
    assert!(display.contains("Command \"foos\" is not defined"));
    assert!(display.contains("Do you want to run \"foo\" instead?  (yes/no) [no]:"));
    Ok(())
}

#[test]
fn testSetRunCustomDefaultCommand() -> R {
    let not_interactive = RunOptions {
        interactive: Some(false),
        ..RunOptions::default()
    };
    let command = foo();

    let mut application = application();
    let name = command.get_name().unwrap_or_default().to_owned();
    application.add_command(command)?;
    application.set_default_command(&name, false)?;

    let mut tester = ApplicationTester::new(application);
    tester.run(PhpArray::new(), not_interactive)?;
    assert_eq!(
        "called\n",
        tester.get_display(false)?,
        "Application runs the default set command if different from 'list' command"
    );

    // CustomDefaultCommandApplication: its constructor adds FooCommand
    // and makes it the default command
    let mut application = Application::default();
    let command = foo();
    let name = command.get_name().unwrap_or_default().to_owned();
    application.add_command(command)?;
    application.set_default_command(&name, false)?;
    application.set_auto_exit(false);

    let mut tester = ApplicationTester::new(application);
    tester.run(PhpArray::new(), not_interactive)?;

    assert_eq!(
        "called\n",
        tester.get_display(false)?,
        "Application runs the default set command if different from 'list' command"
    );
    Ok(())
}

#[test]
fn testSetRunCustomDefaultCommandWithOption() -> R {
    let command = foo_opt();

    let mut application = application();
    let name = command.get_name().unwrap_or_default().to_owned();
    application.add_command(command)?;
    application.set_default_command(&name, false)?;

    let mut tester = ApplicationTester::new(application);
    tester.run(
        input(&[("--fooopt", "opt".into())]),
        RunOptions {
            interactive: Some(false),
            ..RunOptions::default()
        },
    )?;

    assert_eq!(
        "called\nopt\n",
        tester.get_display(false)?,
        "Application runs the default set command if different from 'list' command"
    );
    Ok(())
}

#[test]
fn testItRemovesArgumentsFromInputDefinitionOnSingleCommandApplication() -> R {
    let mut application = application();
    application.set_catch_exceptions(false);

    application.set_default_command("list", true)?; // It's a single command application.

    let input_definition = application.get_definition()?;

    // $inputDefinition->setArguments() is called to remove default arguments.
    assert_eq!(0, input_definition.get_argument_count());
    assert!(!input_definition.has_argument("command"));

    // $inputDefinition->setOptions() is not called to leave default options as they are.
    assert!(input_definition.has_option("help"));
    assert!(input_definition.has_option("quiet"));
    assert!(input_definition.has_option("verbose"));
    assert!(input_definition.has_option("version"));
    assert!(input_definition.has_option("ansi"));
    assert!(input_definition.has_negation("no-ansi"));
    assert!(!input_definition.has_option("no-ansi"));
    assert!(input_definition.has_option("no-interaction"));
    Ok(())
}

#[test]
fn testDoesNotFindHiddenCommandAsAlternativeIfHelpOptionIsPresent() -> R {
    let mut application = application();
    application.add_command(foo_hidden())?;

    let mut tester = ApplicationTester::new(application);
    tester.set_inputs(["yes"]);
    tester.run(
        input(&[("command", "foohidden".into()), ("--help", true.into())]),
        RunOptions::default(),
    )?;

    let display = tester.get_display(true)?;
    assert!(display.contains("Command \"foohidden\" is not defined."));
    assert!(!display.contains("Did you mean"));
    assert!(!display.contains("Do you want to run"));
    assert_eq!(FAILURE, tester.get_status_code()?);
    Ok(())
}

/// `new \Foo2Command()`.
fn foo2() -> Command {
    new_fixture(Fixture {
        class: "Foo2Command",
        name: "foo1:bar",
        aliases: &["afoobar2"],
        description: "The foo1:bar command",
        hidden: false,
        option: false,
        execute: |_, _| Ok(0),
    })
}

/// `new \FoobarCommand()`.
fn foobar() -> Command {
    new_fixture(Fixture {
        class: "FoobarCommand",
        name: "foobar:foo",
        aliases: &[],
        description: "The foobar:foo command",
        hidden: false,
        option: false,
        execute: |_, _| Ok(0),
    })
}

/// `ensureStaticCommandHelp($application)`.
fn ensure_static_command_help(application: &mut Application) -> R {
    for (_, command) in application.all(None)? {
        let mut command = command.lock();
        let help = command
            .get_help()
            .replace("%command.full_name%", "app/console %command.name%")
            .replace("%command.invocation%", "app/console %command.name%");
        command.set_help(&help);
    }
    Ok(())
}

fn undecorated() -> RunOptions {
    RunOptions {
        decorated: Some(false),
        ..RunOptions::default()
    }
}

#[test]
fn testDontRunAlternativeNamespaceName() -> R {
    let mut application = Application::default();
    application.add_command(SharedCommand::new(foo1()))?;
    application.set_auto_exit(false);
    let mut tester = ApplicationTester::new(application);
    tester.run(command("foos:bar1"), undecorated())?;
    assert_eq!(
        fixture("application.dont_run_alternative_namespace_name.txt"),
        tester.get_display(true)?
    );
    Ok(())
}

#[test]
fn testHasGet() -> R {
    let mut application = Application::default();
    assert!(
        application.has("list")?,
        "->has() returns true if a named command is registered"
    );
    assert!(
        !application.has("afoobar")?,
        "->has() returns false if a named command is not registered"
    );

    let foo = SharedCommand::new(foo());
    application.add_command(foo.clone())?;
    assert!(
        application.has("afoobar")?,
        "->has() returns true if an alias is registered"
    );
    assert!(
        foo.ptr_eq(&application.get("foo:bar")?),
        "->get() returns a command by name"
    );
    assert!(
        foo.ptr_eq(&application.get("afoobar")?),
        "->get() returns a command by alias"
    );

    let mut application = self::application();
    application.add_command(self::foo())?;
    let mut tester = ApplicationTester::new(application);
    tester.run(
        input(&[("command", "foo:bar".into()), ("--help", true.into())]),
        RunOptions {
            decorated: Some(false),
            ..RunOptions::default()
        },
    )?;
    let display = tester.get_display(false)?;
    assert!(
        display.contains("Display help for the given command."),
        "the help command runs if --help is provided as the input: {display}"
    );
    Ok(())
}

#[test]
#[expect(clippy::too_many_lines, reason = "one test, as upstream's")]
fn testRun() -> R {
    use php2rs_rustfony_console::env::set_server_argv;
    use php2rs_rustfony_console::output::output::{VERBOSITY_DEBUG, VERBOSITY_VERY_VERBOSE};

    // what Foo1Command keeps: whether its input is an ArgvInput and its
    // output a ConsoleOutput
    static SEEN: Mutex<Option<(bool, bool)>> = Mutex::new(None);

    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);
    let command = SharedCommand::new(new_fixture(Fixture {
        class: "Foo1Command",
        name: "foo:bar1",
        aliases: &["afoobar1"],
        description: "The foo:bar1 command",
        hidden: false,
        option: false,
        execute: |input, output| {
            let argv = !input.get_raw_tokens(false)?.is_empty();
            let console_output = output.get_error_output().is_some();
            *SEEN.lock().unwrap() = Some((argv, console_output));
            Ok(0)
        },
    }));
    application.add_command(command)?;
    set_server_argv(Some(vec!["cli.php".to_owned(), "foo:bar1".to_owned()]));

    application.run_default()?;
    set_server_argv(None);

    let seen = SEEN.lock().unwrap().take();
    assert!(
        seen.is_some_and(|(argv, _)| argv),
        "->run() creates an ArgvInput by default if none is given"
    );
    assert!(
        seen.is_some_and(|(_, console_output)| console_output),
        "->run() creates a ConsoleOutput by default if none is given"
    );

    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);

    ensure_static_command_help(&mut application)?;
    let mut tester = ApplicationTester::new(application);

    tester.run(PhpArray::new(), undecorated())?;
    assert_eq!(
        fixture("application_run1.txt"),
        tester.get_display(true)?,
        "->run() runs the list command if no argument is passed"
    );

    tester.run(input(&[("--help", true.into())]), undecorated())?;
    assert_eq!(
        fixture("application_run2.txt"),
        tester.get_display(true)?,
        "->run() runs the help command if --help is passed"
    );

    tester.run(input(&[("-h", true.into())]), undecorated())?;
    assert_eq!(
        fixture("application_run2.txt"),
        tester.get_display(true)?,
        "->run() runs the help command if -h is passed"
    );

    tester.run(
        input(&[("command", "list".into()), ("--help", true.into())]),
        undecorated(),
    )?;
    assert_eq!(
        fixture("application_run3.txt"),
        tester.get_display(true)?,
        "->run() displays the help if --help is passed"
    );

    tester.run(
        input(&[("command", "list".into()), ("-h", true.into())]),
        undecorated(),
    )?;
    assert_eq!(
        fixture("application_run3.txt"),
        tester.get_display(true)?,
        "->run() displays the help if -h is passed"
    );

    tester.run(input(&[("--ansi", true.into())]), RunOptions::default())?;
    assert!(
        tester.get_output().unwrap().is_decorated(),
        "->run() forces color output if --ansi is passed"
    );

    tester.run(input(&[("--no-ansi", true.into())]), RunOptions::default())?;
    assert!(
        !tester.get_output().unwrap().is_decorated(),
        "->run() forces color output to be disabled if --no-ansi is passed"
    );

    tester.run(input(&[("--version", true.into())]), undecorated())?;
    assert_eq!(
        fixture("application_run4.txt"),
        tester.get_display(true)?,
        "->run() displays the program version if --version is passed"
    );

    tester.run(input(&[("-V", true.into())]), undecorated())?;
    assert_eq!(
        fixture("application_run4.txt"),
        tester.get_display(true)?,
        "->run() displays the program version if -v is passed"
    );

    for quiet in ["--quiet", "-q"] {
        tester.run(
            input(&[("command", "list".into()), (quiet, true.into())]),
            RunOptions::default(),
        )?;
        assert_eq!(
            "",
            tester.get_display(false)?,
            "->run() removes all output if {quiet} is passed"
        );
        assert!(
            !tester.get_input().unwrap().is_interactive(),
            "->run() sets off the interactive mode if {quiet} is passed"
        );
    }

    let verbosities: [(&str, Value, i64); 8] = [
        ("--verbose", true.into(), VERBOSITY_VERBOSE),
        ("--verbose", 1.into(), VERBOSITY_VERBOSE),
        ("--verbose", 2.into(), VERBOSITY_VERY_VERBOSE),
        ("--verbose", 3.into(), VERBOSITY_DEBUG),
        ("--verbose", 4.into(), VERBOSITY_VERBOSE),
        ("-v", true.into(), VERBOSITY_VERBOSE),
        ("-vv", true.into(), VERBOSITY_VERY_VERBOSE),
        ("-vvv", true.into(), VERBOSITY_DEBUG),
    ];
    for (option, value, verbosity) in verbosities {
        tester.run(
            input(&[("command", "list".into()), (option, value.clone())]),
            RunOptions::default(),
        )?;
        assert_eq!(
            verbosity,
            tester.get_output().unwrap().get_verbosity(),
            "->run() sets the output verbosity if {option}={value:?} is passed"
        );
    }

    tester.run(
        input(&[("command", "help".into()), ("--help", true.into())]),
        undecorated(),
    )?;
    assert_eq!(
        fixture("application_run5.txt"),
        tester.get_display(true)?,
        "->run() displays the help if --help is passed"
    );

    tester.run(
        input(&[("command", "help".into()), ("-h", true.into())]),
        undecorated(),
    )?;
    assert_eq!(
        fixture("application_run5.txt"),
        tester.get_display(true)?,
        "->run() displays the help if -h is passed"
    );

    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);
    application.add_command(SharedCommand::new(foo()))?;
    let mut tester = ApplicationTester::new(application);

    tester.run(
        input(&[
            ("command", "foo:bar".into()),
            ("--no-interaction", true.into()),
        ]),
        undecorated(),
    )?;
    assert_eq!(
        "called\n",
        tester.get_display(false)?,
        "->run() does not call interact() if --no-interaction is passed"
    );

    tester.run(
        input(&[("command", "foo:bar".into()), ("-n", true.into())]),
        undecorated(),
    )?;
    assert_eq!(
        "called\n",
        tester.get_display(false)?,
        "->run() does not call interact() if -n is passed"
    );
    Ok(())
}

#[test]
fn testRunNamespace() -> R {
    putenv("COLUMNS", Some("120"));
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.add_command(SharedCommand::new(foo()))?;
    application.add_command(SharedCommand::new(foo1()))?;
    application.add_command(SharedCommand::new(foo2()))?;
    let mut tester = ApplicationTester::new(application);
    tester.run(command("foo"), undecorated())?;
    let display = tester.get_display(true)?;
    let display = display.trim();
    assert!(display.contains("Available commands for the \"foo\" namespace:"));
    assert!(display.contains("The foo:bar command"));
    assert!(display.contains("The foo:bar1 command"));
    Ok(())
}

#[test]
fn testRunWithGlobalOptionAndNoCommand() -> R {
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);
    application.with_definition(|definition| {
        definition.add_option(InputOption::new(
            "foo",
            Shortcut::One("f"),
            Some(input_option::VALUE_OPTIONAL),
            "",
            Value::Null,
            SuggestedValues::None,
        )?)
    })?;

    let mut output = StreamOutput::new(Vec::new(), false, VERBOSITY_NORMAL, None, None);
    let mut input = Input::argv(&["cli.php", "--foo", "bar"], None)?;

    assert_eq!(0, application.run(&mut input, &mut output)?);
    Ok(())
}

#[test]
fn testSetRunCustomSingleCommand() -> R {
    let command = SharedCommand::new(foo());

    let mut application = Application::default();
    application.set_auto_exit(false);
    application.add_command(command.clone())?;
    application.set_default_command(&command.name().unwrap_or_default(), true)?;

    let mut tester = ApplicationTester::new(application);

    tester.run(PhpArray::new(), RunOptions::default())?;
    assert!(tester.get_display(false)?.contains("called"));

    tester.run(input(&[("--help", true.into())]), RunOptions::default())?;
    assert!(tester.get_display(false)?.contains("The foo:bar command"));
    Ok(())
}

#[test]
fn testSilentHelp() -> R {
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);

    let mut tester = ApplicationTester::new(application);
    tester.run(
        input(&[("-h", true.into()), ("-q", true.into())]),
        undecorated(),
    )?;

    assert_eq!("", tester.get_display(true)?);
    Ok(())
}

#[test]
fn testsPreservedHelpOptionWhenItsAnAlternative() -> R {
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.add_command(SharedCommand::new(foobar()))?;

    let mut tester = ApplicationTester::new(application);
    tester.set_inputs(["yes"]);
    tester.run(
        input(&[("command", "foobarfoo".into()), ("--help", true.into())]),
        RunOptions::default(),
    )?;

    let display = tester.get_display(true)?;
    assert!(display.contains("Command \"foobarfoo\" is not defined."));
    assert!(display.contains("Do you want to run \"foobar:foo\" instead?"));
    assert!(display.contains("The foobar:foo command"));
    assert_eq!(0, tester.get_status_code()?);
    Ok(())
}
