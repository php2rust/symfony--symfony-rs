//! The `CommandTesterTest` tests of `execute()`, `setInputs()` and
//! `run()`, with upstream's names and assertions. A command's code asks its helper set's `question`
//! helper, as upstream's `$command->getHelper('question')` does.
//!
//! Upstream: symfony/console Tests/Tester/CommandTesterTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_console::application::Application;
use symfony_console::command::command::{Code, Command};
use symfony_console::exception::Result;
use symfony_console::helper::helper_set::HelperSet;
use symfony_console::helper::question_helper::QuestionHelper;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::output::output::{OutputInterface, VERBOSITY_VERBOSE, VERBOSITY_VERY_VERBOSE};
use symfony_console::question::question::Question;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions, RunOptions};

const QUESTIONS: [&str; 3] = [
    "What's your name?",
    "How are you?",
    "Where do you come from?",
];

/// `new Command('foo')` with `new HelperSet([new QuestionHelper()])` and
/// `code`, given the set's question helper.
fn command(
    code: impl Fn(&QuestionHelper, &mut Input, &mut dyn OutputInterface) -> Result<i64>
    + Send
    + Sync
    + 'static,
) -> Command {
    let helper_set = Arc::new(HelperSet::new(vec![(
        None,
        Arc::new(QuestionHelper::new()),
    )]));
    let mut command = Command::new(Some("foo"), None).expect("command");
    command.set_helper_set(Arc::clone(&helper_set));
    command.set_code(Code::closure(move |input, output| {
        let helper = helper_set.get("question")?;
        let helper = helper
            .downcast_ref::<QuestionHelper>()
            .expect("the question helper");
        code(helper, input, output)
    }));
    command
}

#[test]
fn testCommandWithInputs() {
    let command = command(|helper, input, output| {
        helper.ask(input, output, &Question::new(QUESTIONS[0], Value::Null))?;
        helper.ask(input, output, &Question::new(QUESTIONS[1], Value::Null))?;
        helper.ask(input, output, &Question::new(QUESTIONS[2], Value::Null))?;

        Ok(0)
    });

    let mut tester = CommandTester::new(command);
    tester.set_inputs(["Bobby", "Fine", "France"]);
    let status = tester.execute(PhpArray::new(), ExecuteOptions::default());

    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));
    assert_eq!(
        QUESTIONS.join(""),
        tester.get_display(true).expect("display")
    );
}

#[test]
fn testCommandWithMultilineInputs() {
    let question = "What is your address?";

    let command = command(move |helper, input, output| {
        let mut multiline = Question::new(question, Value::Null);
        multiline.set_multiline(true);
        let answer = helper.ask(input, output, &multiline)?;
        output.write(&String::from_utf8_lossy(
            answer.as_string().map_or(&b""[..], |s| s.as_bytes()),
        ))?;
        let rest = input.get_stream().expect("a stream").get_contents()?;
        output.write(&String::from_utf8_lossy(&rest))?;

        Ok(0)
    });

    let mut tester = CommandTester::new(command);

    let address = "31 Spooner Street\nQuahog";
    tester.set_inputs([format!("{address}\x04"), address.to_owned()]);
    let status = tester.execute(PhpArray::new(), ExecuteOptions::default());

    assert_eq!(0, status.expect("status"));
    assert_eq!(
        format!("{question}{address}{address}\n"),
        tester.get_display(false).expect("display")
    );
}

#[test]
fn testCommandWithDefaultInputs() {
    let command = command(|helper, input, output| {
        helper.ask(input, output, &Question::new(QUESTIONS[0], "Bobby"))?;
        helper.ask(input, output, &Question::new(QUESTIONS[1], "Fine"))?;
        helper.ask(input, output, &Question::new(QUESTIONS[2], "France"))?;

        Ok(0)
    });

    let mut tester = CommandTester::new(command);
    tester.set_inputs(["", "", ""]);
    let status = tester.execute(PhpArray::new(), ExecuteOptions::default());

    assert_eq!(0, status.expect("status"));
    assert_eq!(
        QUESTIONS.join(""),
        tester.get_display(true).expect("display")
    );
}

fn four_questions() -> Command {
    command(|helper, input, output| {
        let choices = PhpArray::list(vec![Value::from("a"), Value::from("b")]);
        helper.ask(
            input,
            output,
            &Question::choice("choice", choices, Value::Null)?,
        )?;
        helper.ask(input, output, &Question::new(QUESTIONS[0], Value::Null))?;
        helper.ask(input, output, &Question::new(QUESTIONS[1], Value::Null))?;
        helper.ask(input, output, &Question::new(QUESTIONS[2], Value::Null))?;

        Ok(0)
    })
}

#[test]
fn testCommandWithWrongInputsNumber() {
    let mut tester = CommandTester::new(four_questions());
    tester.set_inputs(["a", "Bobby", "Fine"]);

    let error = tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .expect_err("RuntimeException");
    assert!(error.is_runtime());
    assert!(error.message().contains("Aborted."));
}

#[test]
fn testCommandWithQuestionsButNoInputs() {
    let mut tester = CommandTester::new(four_questions());

    let error = tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .expect_err("RuntimeException");
    assert!(error.is_runtime());
    assert!(error.message().contains("Aborted"));
}

#[test]
fn testSymfonyStyleCommandWithInputs() {
    let mut command = Command::new(Some("foo"), None).expect("command");
    command.set_code(Code::closure(|input, output| {
        let mut io = SymfonyStyle::new(input, output)?;
        io.ask(QUESTIONS[0], None, None)?;
        io.ask(QUESTIONS[1], None, None)?;
        io.ask(QUESTIONS[2], None, None)?;

        Ok(0)
    }));

    let mut tester = CommandTester::new(command);
    tester.set_inputs(["Bobby", "Fine", "France"]);
    let status = tester.execute(PhpArray::new(), ExecuteOptions::default());

    assert_eq!(0, status.expect("status"));
}

/// `setUp()`: a `foo` command with `command` and `foo` arguments that
/// writes `foo`, and its tester after `execute(['foo' => 'bar'],
/// ['interactive' => false, 'decorated' => false, 'verbosity' =>
/// Output::VERBOSITY_VERBOSE])`.
fn set_up() -> CommandTester {
    let mut command = Command::new(Some("foo"), None).expect("command");
    for name in ["command", "foo"] {
        command
            .add_argument(name, None, "", Value::Null, SuggestedValues::None)
            .expect("argument");
    }
    command.set_code(Code::closure(|_input, output| {
        output.writeln("foo")?;

        Ok(0)
    }));

    let mut tester = CommandTester::new(command);
    tester
        .execute(
            php_array!["foo" => "bar"],
            ExecuteOptions {
                interactive: Some(false),
                decorated: Some(false),
                verbosity: Some(VERBOSITY_VERBOSE),
            },
        )
        .expect("execute");
    tester
}

#[test]
fn testExecute() {
    let mut tester = set_up();
    let interactive = tester.get_input().expect("input").is_interactive();
    let output = tester.get_output().expect("output");
    // ->execute() takes an interactive option, a decorated option and a verbosity option
    assert_eq!(
        (interactive, output.is_decorated(), output.get_verbosity()),
        (false, false, VERBOSITY_VERBOSE)
    );
}

#[test]
fn testGetInput() {
    let tester = set_up();
    // ->getInput() returns the current input instance
    assert_eq!(
        Value::from("bar"),
        tester
            .get_input()
            .expect("input")
            .get_argument("foo")
            .expect("foo")
    );
}

#[test]
fn testGetOutput() {
    let mut tester = set_up();
    let output = tester.get_output().expect("output");
    // ->getOutput() returns the current output instance
    assert_eq!(b"foo\n".to_vec(), *output.get_stream());
}

#[test]
fn testGetDisplay() {
    let mut tester = set_up();
    // ->getDisplay() returns the display of the last execution
    assert_eq!("foo\n", tester.get_display(true).expect("display"));
}

#[test]
fn testGetDisplayWithoutCallingExecuteBefore() {
    let mut tester = CommandTester::new(Command::new(None, None).expect("command"));
    let error = tester.get_display(true).expect_err("RuntimeException");
    assert_eq!(
        (
            error.class(),
            error.message().contains("Output not initialized")
        ),
        ("RuntimeException", true)
    );
}

#[test]
fn testGetStatusCode() {
    let tester = set_up();
    // ->getStatusCode() returns the status code
    assert_eq!(0, tester.get_status_code().expect("status code"));
}

#[test]
fn testGetStatusCodeWithoutCallingExecuteBefore() {
    let tester = CommandTester::new(Command::new(None, None).expect("command"));
    let error = tester.get_status_code().expect_err("RuntimeException");
    assert_eq!(
        (
            error.class(),
            error.message().contains("Status code not initialized")
        ),
        ("RuntimeException", true)
    );
}

#[test]
fn testCommandFromApplication() {
    let mut application = Application::default();
    application.set_auto_exit(false);

    let mut command = Command::new(Some("foo"), None).expect("command");
    command.set_code(Code::closure(|_input, output| {
        output.writeln("foo")?;

        Ok(0)
    }));

    application.add_command(command).expect("addCommand");

    let mut tester = CommandTester::new(application.find("foo").expect("foo"));

    // check that there is no need to pass the command name here
    assert_eq!(
        0,
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .expect("execute")
    );
}

#[test]
fn testErrorOutput() {
    let mut command = Command::new(Some("foo"), None).expect("command");
    for name in ["command", "foo"] {
        command
            .add_argument(name, None, "", Value::Null, SuggestedValues::None)
            .expect("argument");
    }
    command.set_code(Code::closure(|_input, output| {
        output
            .get_error_output()
            .expect("an error output")
            .write("foo")?;

        Ok(0)
    }));

    let mut tester = CommandTester::new(command);
    tester.set_capture_stderr_separately(true);
    tester
        .execute(php_array!["foo" => "bar"], ExecuteOptions::default())
        .expect("execute");

    assert_eq!("foo", tester.get_error_output(false).expect("error output"));
}

/// What `createDisplayConfigurationCommand()` records:
/// `[interactive, verbosity, decorated]`.
type DisplayConfiguration = Arc<std::sync::Mutex<Option<(bool, i64, bool)>>>;

/// `createDisplayConfigurationCommand($config)`.
fn create_display_configuration_command(config: &DisplayConfiguration) -> Command {
    let config = Arc::clone(config);
    let mut command = Command::new(Some("foo"), None).expect("command");
    command.set_code(Code::closure(move |input, output| {
        *config.lock().expect("config") = Some((
            input.is_interactive(),
            output.get_verbosity(),
            output.is_decorated(),
        ));

        Ok(0)
    }));
    command
}

#[test]
fn testItExecutesTheTestedCommandWithTheSameConfigAsThePreviousApiByDefault() {
    let old_config = DisplayConfiguration::default();
    let new_config = DisplayConfiguration::default();

    let mut old_tester = CommandTester::new(create_display_configuration_command(&old_config));
    old_tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .expect("execute");

    let new_tester = CommandTester::new(create_display_configuration_command(&new_config));
    new_tester
        .run(PhpArray::new(), RunOptions::default())
        .expect("run");

    let old_config = *old_config.lock().expect("config");
    // Sanity check
    assert_eq!(
        (old_config.is_some(), old_config),
        (true, *new_config.lock().expect("config"))
    );
}

#[test]
fn testItCanConfigureTheExecutedCommand() {
    let config = DisplayConfiguration::default();

    let test = CommandTester::new(create_display_configuration_command(&config));
    test.run(
        PhpArray::new(),
        RunOptions {
            interactive: Some(true),
            decorated: Some(false),
            verbosity: Some(VERBOSITY_VERY_VERBOSE),
            ..RunOptions::default()
        },
    )
    .expect("run");

    assert_eq!(
        Some((true, VERBOSITY_VERY_VERBOSE, false)),
        *config.lock().expect("config")
    );
}

#[test]
fn testItCanTestTheExecutionResult() {
    let mut command = Command::new(Some("foo"), None).expect("command");
    command.set_code(Code::closure(|_input, output| {
        output.writeln("bar")?;

        Ok(0)
    }));

    let result = CommandTester::new(command)
        .run(PhpArray::new(), RunOptions::default())
        .expect("run");

    // assertCommandIsSuccessful(), then the status code and the display
    assert_eq!(
        (result.status_code, result.get_display(true)),
        (0, "bar\n".to_owned())
    );
}

#[test]
fn testItCanTestACommandWritingAGenerator() {
    let mut command = Command::new(Some("foo"), None).expect("command");
    command.set_code(Code::closure(|_input, output| {
        // writeln() of a generator yielding 'bar' then 'baz': its messages
        output.write_messages(&["bar", "baz"], true, 0)?;

        Ok(0)
    }));

    let result = CommandTester::new(command)
        .run(PhpArray::new(), RunOptions::default())
        .expect("run");

    assert_eq!(
        (result.get_output(true), result.get_display(true)),
        ("bar\nbaz\n".to_owned(), "bar\nbaz\n".to_owned())
    );
}

#[test]
fn testItProvidesUserInputs() {
    let command = command(|helper, input, output| {
        helper.ask(input, output, &Question::new(QUESTIONS[0], Value::Null))?;
        helper.ask(input, output, &Question::new(QUESTIONS[1], Value::Null))?;
        helper.ask(input, output, &Question::new(QUESTIONS[2], Value::Null))?;

        Ok(0)
    });

    let tester = CommandTester::new(command);
    let result = tester
        .run(
            PhpArray::new(),
            RunOptions {
                interactive_inputs: vec![
                    "Bobby".to_owned(),
                    "Fine".to_owned(),
                    "France".to_owned(),
                ],
                ..RunOptions::default()
            },
        )
        .expect("run");

    // assertCommandResultEquals($result, 0, '', implode('', $questions), implode('', $questions))
    assert_eq!(
        (
            result.status_code,
            result.get_output(false),
            result.get_error_output(false),
            result.get_display(true)
        ),
        (0, String::new(), QUESTIONS.join(""), QUESTIONS.join(""))
    );
}
