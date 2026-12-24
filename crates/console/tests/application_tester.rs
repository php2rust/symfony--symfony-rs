//! `ApplicationTesterTest`, with upstream's names and assertions.
//!
//! `setUp()` is `set_up()`, called by each test. The `$_ENV`,
//! `$_SERVER` and `putenv()` cases of the shell verbosity provider are
//! the rows of one table.
//!
//! Upstream: symfony/console Tests/Tester/ApplicationTesterTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::Application;
use php2rs_rustfony_console::command::command::Code;
use php2rs_rustfony_console::env::{putenv, set_env, set_server};
use php2rs_rustfony_console::helper::question_helper::QuestionHelper;
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::output::output::VERBOSITY_VERBOSE;
use php2rs_rustfony_console::question::question::Question;
use php2rs_rustfony_console::tester::application_tester::{ApplicationTester, RunOptions};

type R = Result<(), ConsoleError>;

fn input(pairs: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, Value::from(*value));
    }
    array
}

fn set_up() -> Result<ApplicationTester, ConsoleError> {
    let mut application = Application::default();
    application.set_auto_exit(false);
    let command = application.register("foo")?.expect("registered");
    command
        .lock()
        .add_argument("foo", None, "", Value::Null, SuggestedValues::None)?
        .set_code(Code::closure(|_, output| {
            output.writeln("foo")?;

            Ok(0)
        }));

    let mut tester = ApplicationTester::new(application);
    tester.run(
        input(&[("command", "foo"), ("foo", "bar")]),
        RunOptions {
            interactive: Some(false),
            decorated: Some(false),
            verbosity: Some(VERBOSITY_VERBOSE),
            ..RunOptions::default()
        },
    )?;
    Ok(tester)
}

#[test]
fn testRun() -> R {
    let mut tester = set_up()?;
    assert!(
        !tester.get_input().expect("input").is_interactive(),
        "->execute() takes an interactive option"
    );
    let output = tester.get_output().expect("output");
    assert!(
        !output.is_decorated(),
        "->execute() takes a decorated option"
    );
    assert_eq!(
        VERBOSITY_VERBOSE,
        output.get_verbosity(),
        "->execute() takes a verbosity option"
    );
    Ok(())
}

#[test]
fn testGetInput() -> R {
    let tester = set_up()?;
    assert_eq!(
        Value::from("bar"),
        tester.get_input().expect("input").get_argument("foo")?,
        "->getInput() returns the current input instance"
    );
    Ok(())
}

#[test]
fn testGetOutput() -> R {
    let tester = set_up()?;
    // the output's stream is the buffer get_display() reads
    assert_eq!(
        "foo\n",
        tester.get_display(false)?,
        "->getOutput() returns the current output instance"
    );
    Ok(())
}

#[test]
fn testGetDisplay() -> R {
    let tester = set_up()?;
    assert_eq!(
        "foo\n",
        tester.get_display(false)?,
        "->getDisplay() returns the display of the last execution"
    );
    Ok(())
}

#[test]
fn testSetInputs() -> R {
    let mut application = Application::default();
    application.set_auto_exit(false);
    let command = application.register("foo")?.expect("registered");
    command.lock().set_code(Code::closure(|input, output| {
        let helper = QuestionHelper::new();
        helper.ask(input, output, &Question::new("Q1", Value::Null))?;
        helper.ask(input, output, &Question::new("Q2", Value::Null))?;
        helper.ask(input, output, &Question::new("Q3", Value::Null))?;

        Ok(0)
    }));
    let mut tester = ApplicationTester::new(application);

    tester.set_inputs(["I1", "I2", "I3"]);
    tester.run(input(&[("command", "foo")]), RunOptions::default())?;

    assert_eq!(0, tester.get_status_code()?);
    assert_eq!("Q1Q2Q3", tester.get_display(true)?);
    Ok(())
}

#[test]
fn testGetStatusCode() -> R {
    let tester = set_up()?;
    assert_eq!(
        0,
        tester.get_status_code()?,
        "->getStatusCode() returns the status code"
    );
    Ok(())
}

#[test]
fn testShellVerbosityDoesNotOverrideInteractiveAndVerbosity() -> R {
    // provideShellVerbositySources()
    type Set = fn(Option<&str>);
    let sources: [(&str, Set); 3] = [
        ("putenv", |v| putenv("SHELL_VERBOSITY", v)),
        ("$_ENV", |v| set_env("SHELL_VERBOSITY", v)),
        ("$_SERVER", |v| set_server("SHELL_VERBOSITY", v)),
    ];
    for (name, set) in sources {
        set(Some("-1"));

        let mut application = Application::default();
        application.set_auto_exit(false);
        let command = application.register("foo")?.expect("registered");
        command.lock().set_code(Code::closure(|_, output| {
            output.writeln("foo")?;

            Ok(0)
        }));

        let mut tester = ApplicationTester::new(application);
        let result = tester.run(
            input(&[("command", "foo")]),
            RunOptions {
                interactive: Some(true),
                ..RunOptions::default()
            },
        );

        set(None);
        result?;
        assert!(
            tester.get_input().expect("input").is_interactive(),
            "{name}"
        );
        assert_eq!("foo\n", tester.get_display(false)?, "{name}");
    }
    Ok(())
}

#[test]
fn testErrorOutput() -> R {
    let mut application = Application::default();
    application.set_auto_exit(false);
    let command = application.register("foo")?.expect("registered");
    command
        .lock()
        .add_argument("foo", None, "", Value::Null, SuggestedValues::None)?
        .set_code(Code::closure(|_, output| {
            output
                .get_error_output()
                .expect("a ConsoleOutput")
                .write("foo")?;

            Ok(0)
        }));

    let mut tester = ApplicationTester::new(application);
    tester.run(
        input(&[("command", "foo"), ("foo", "bar")]),
        RunOptions {
            capture_stderr_separately: true,
            ..RunOptions::default()
        },
    )?;

    assert_eq!("foo", tester.get_error_output(false)?);
    Ok(())
}
