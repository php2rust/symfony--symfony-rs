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

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console::application::Application;
use php2rs_rustfony_console::attribute::argument::Argument;
use php2rs_rustfony_console::attribute::as_command::AsCommand;
use php2rs_rustfony_console::attribute::ask_choice::AskChoice;
use php2rs_rustfony_console::attribute::reflection::reflection_member::Parameter;
use php2rs_rustfony_console::command::command::{Code, Command, CommandHandler, SUCCESS};
use php2rs_rustfony_console::command::invokable_command::Function;
use php2rs_rustfony_console::exception::Result;
use php2rs_rustfony_console::helper::helper_set::HelperSet;
use php2rs_rustfony_console::helper::question_helper::QuestionHelper;
use php2rs_rustfony_console::helper::table::Row;
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::output::console_section_output::ConsoleSectionOutput;
use php2rs_rustfony_console::output::output::{
    BufferedOutput, OutputInterface, VERBOSITY_QUIET, VERBOSITY_VERBOSE, VERBOSITY_VERY_VERBOSE,
};
use php2rs_rustfony_console::question::question::Question;
use php2rs_rustfony_console::style::symfony_style::{DefinitionItem, SymfonyStyle};
use php2rs_rustfony_console::tester::command_tester::{CommandTester, ExecuteOptions, RunOptions};
use rstest::rstest;
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;

use super::invokable_fixtures;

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

/// `new CommandTester(new $class())` for an invokable fixture.
fn invokable_tester(function: Function) -> CommandTester {
    CommandTester::from_code(Code::from(function)).expect("CommandTester")
}

/// `execute([], ['interactive' => true])` after `setInputs($inputs)`,
/// asserting `assertCommandIsSuccessful()`; the display.
fn execute_interactively(function: Function, inputs: &[&str]) -> String {
    let mut tester = invokable_tester(function);
    tester.set_inputs(inputs.iter().copied());
    let status = tester.execute(
        PhpArray::new(),
        ExecuteOptions {
            interactive: Some(true),
            ..ExecuteOptions::default()
        },
    );

    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));
    tester.get_display(false).expect("display")
}

#[rstest]
#[case::all_set(
    php_array![
        "username" => "user1",
        "email" => "user1@example.com",
        "password" => "password123",
        "--admin" => true,
        "--active" => false,
        "--status" => "verified",
        "--group" => "admins",
        "--group-description" => "Super Administrators",
    ],
    "user1\nuser1@example.com\npassword123\nyes\nno\nverified\nadmins\nSuper Administrators\n"
)]
#[case::only_required_arguments(
    php_array!["username" => "test", "email" => "test@example.com", "password" => "password123"],
    "test\ntest@example.com\npassword123\nno\nyes\nunverified\nusers\nStandard Users\n"
)]
#[case::admin_enabled_with_defaults(
    php_array![
        "username" => "admin",
        "email" => "admin@example.com",
        "password" => "admin123",
        "--admin" => true,
    ],
    "admin\nadmin@example.com\nadmin123\nyes\nyes\nunverified\nusers\nStandard Users\n"
)]
#[case::custom_group_with_defaults(
    php_array![
        "username" => "user",
        "email" => "user@custom.com",
        "password" => "custom123",
        "--group" => "moderators",
        "--group-description" => "System Moderators",
    ],
    "user\nuser@custom.com\ncustom123\nno\nyes\nunverified\nmoderators\nSystem Moderators\n"
)]
#[case::defaults_with_interactive(
    php_array!["username" => "user"],
    "user\nuser.interactive@command.com\nuser-dto-interactive-password\nno\nyes\nunverified\nusers\nStandard Users\n"
)]
fn testInvokableWithInputAttribute(#[case] input: PhpArray, #[case] output: &str) {
    let mut tester = invokable_tester(invokable_fixtures::input_command());
    let status = tester.execute(input, ExecuteOptions::default());

    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));
    assert_eq!(output, tester.get_display(true).expect("display"));
}

#[test]
fn testInvokableDefinitionWithInputAttribute() {
    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application
        .add_command(
            Command::new(None, Some(Code::from(invokable_fixtures::input_command())))
                .expect("command"),
        )
        .expect("addCommand");
    application.set_auto_exit(false);

    let mut output = BufferedOutput::new(None, false, None);
    let mut input = Input::array(
        php_array!["command" => "help", "command_name" => "invokable:input:test"],
        None,
    )
    .expect("input");
    let status_code = application.run(&mut input, &mut output).expect("run");

    assert_eq!(0, status_code);
    let display = output.fetch();
    let expected = [
        "Usage:",
        "  invokable:input:test [options] [--] <username> <email> <password>",
        "",
        "Arguments:",
        "  username %S",
        "  email %S",
        "  password %S",
        "",
        "Options:",
        "      --group=GROUP                           [default: \"users\"]",
        "      --group-description=GROUP-DESCRIPTION   [default: \"Standard Users\"]",
        "      --admin %S",
        "      --active|--no-active %S",
        "      --status=STATUS                        [possible values: unverified, verified, locked] [default: \"unverified\"]",
        "%A",
    ]
    .join("\n");
    assert!(
        string_matches_format(expected.as_bytes(), display.as_bytes()),
        "{display}"
    );
}

#[test]
fn testInvokableWithFalsyAnswerInArrayQuestion() {
    let display = execute_interactively(
        invokable_fixtures::ask_array_command(),
        &["v1", "0", "v2", ""],
    );

    assert!(display.contains("Values: v1,0,v2"), "{display}");
}

#[test]
fn testInvokableWithInteractiveQuestionParameter() {
    let display = execute_interactively(
        invokable_fixtures::interactive_attributes_command(),
        &[
            "arg1-value",
            "arg2-value",
            "arg3-value",
            "arg6-value",
            "arg7-value",
            "yes",
            "arg9-v1",
            "arg9-v2",
            "",
            "arg4-value",
            "arg5-value",
        ],
    );

    for expected in [
        "Enter arg1",
        "Arg1: arg1-value",
        "Enter arg2",
        "Arg2: arg2-value",
        "Enter arg3",
        "Arg3: arg3-value",
        "Enter arg6",
        "Arg6: arg6-value",
        "Enter arg7",
        "Arg7: arg7-value",
        "Enter arg8 (yes/no) [no]",
        "Arg8: yes",
        "Enter arg9",
        "Arg9: arg9-v1,arg9-v2",
        "Enter arg4",
        "Arg4: arg4-value",
        "Enter arg5",
        "Arg5: arg5-value",
    ] {
        assert!(display.contains(expected), "{expected} in {display}");
    }
}

#[test]
fn testInvokableWithInteractiveHiddenQuestionParameter() {
    let display = execute_interactively(
        invokable_fixtures::interactive_hidden_question_command(),
        &["arg1-value"],
    );

    assert!(display.contains("Enter arg1"), "{display}");
    assert!(display.contains("Arg1: arg1-value"), "{display}");
}

#[test]
fn testInvokableWithInteractiveChoiceAttribute() {
    let display = execute_interactively(
        invokable_fixtures::interactive_choice_command(),
        &["green", "", "active", "auth,cache"],
    );

    for expected in [
        "Select a color",
        "Color: green",
        "Select a size",
        "Size: medium",
        "Select a status",
        "Status: active",
        "Select features",
        "Features: auth,cache",
    ] {
        assert!(display.contains(expected), "{expected} in {display}");
    }
}

#[test]
fn testInvokableWithInteractiveChoiceAttributeNonDefaultValues() {
    let display = execute_interactively(
        invokable_fixtures::interactive_choice_command(),
        &["blue", "large", "pending", "api"],
    );

    for expected in [
        "Color: blue",
        "Size: large",
        "Status: pending",
        "Features: api",
    ] {
        assert!(display.contains(expected), "{expected} in {display}");
    }
}

#[test]
fn testInvokableWithInteractiveChoiceAttributeInvalidThenValid() {
    // First input 'yellow' is invalid, then 'red' is valid
    let display = execute_interactively(
        invokable_fixtures::interactive_choice_command(),
        &["yellow", "red", "medium", "active", "auth"],
    );

    assert!(display.contains("Value \"yellow\" is invalid"), "{display}");
    assert!(display.contains("Color: red"), "{display}");
}

#[test]
fn testInvokableWithInteractiveChoiceAttributeInvalidEnumValue() {
    // 'unknown' is not a valid enum value, then 'inactive' is valid
    let display = execute_interactively(
        invokable_fixtures::interactive_choice_command(),
        &["red", "medium", "unknown", "inactive", "api"],
    );

    assert!(
        display.contains("Value \"unknown\" is invalid"),
        "{display}"
    );
    assert!(display.contains("Status: inactive"), "{display}");
}

#[test]
fn testInvokableWithInteractiveChoiceAttributeInvalidChoiceNumber() {
    // '5' is not a valid choice number, then '1' (inactive) is valid
    let display = execute_interactively(
        invokable_fixtures::interactive_choice_command(),
        &["red", "medium", "5", "1", "api"],
    );

    assert!(display.contains("Value \"5\" is invalid"), "{display}");
    assert!(display.contains("Status: inactive"), "{display}");
}

#[test]
fn testChoiceWithoutChoicesAndWithoutEnumThrowsException() {
    let mut command = Command::new(Some("foo"), None).expect("command");
    command.set_code(Code::from(Function::closure(
        vec![
            Parameter::new("color")
                .typed("string")
                .with(Argument::default())
                .with(AskChoice::new("Select a color", Vec::<Value>::new())),
        ],
        |_| Ok(Value::Int(0)),
    )));

    let error = command.try_get_definition().expect_err("a LogicException");

    assert_eq!(
        "Symfony\\Component\\Console\\Exception\\LogicException",
        error.class()
    );
    assert!(
        error
            .message()
            .contains("requires either explicit choices or a BackedEnum type"),
        "{}",
        error.message()
    );
}

#[test]
fn testAInvokableCommand() {
    let mut tester = invokable_tester(invokable_fixtures::invokable_test_command());
    let status = tester.execute(PhpArray::new(), ExecuteOptions::default());

    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));
}

#[test]
fn testCallableMethodCommands() {
    for (method, display) in [("__invoke", "cmd0"), ("cmd1", "cmd1"), ("cmd2", "cmd2")] {
        let mut tester = invokable_tester(invokable_fixtures::method_based_test_command(method));
        let status = tester.execute(PhpArray::new(), ExecuteOptions::default());
        // assertCommandIsSuccessful()
        assert_eq!(0, status.expect("status"));
        assert_eq!(display, tester.get_display(false).expect("display"));
    }
}

#[test]
fn testMethodBasedCommandWithApplication() {
    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application
        .add_command(
            Command::new(
                None,
                Some(Code::from(invokable_fixtures::method_based_test_command(
                    "cmd1",
                ))),
            )
            .expect("command"),
        )
        .expect("addCommand");
    application.set_auto_exit(false);

    let mut output = BufferedOutput::new(None, false, None);
    let mut input = Input::array(
        php_array!["command" => "help", "command_name" => "app:cmd0:cmd1"],
        None,
    )
    .expect("input");
    let status_code = application.run(&mut input, &mut output).expect("run");

    let expected = [
        "Usage:",
        "  app:cmd0:cmd1 [<name>]",
        "",
        "Arguments:",
        "  name %S",
        "%A",
    ]
    .join("\n");
    assert_eq!(0, status_code);
    let display = output.fetch();
    assert!(
        string_matches_format(expected.as_bytes(), display.as_bytes()),
        "{display}"
    );
}

/// `InvokableExtendingCommandTestCommand`: `#[AsCommand('invokable:test')]`,
/// extends Command, `__invoke()` returns `Command::SUCCESS`.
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

#[test]
fn testAInvokableExtendedCommand() {
    let command =
        Command::with_handler(InvokableExtendingCommandTestCommand, None).expect("command");

    let mut tester = CommandTester::new(command);
    let status = tester.execute(PhpArray::new(), ExecuteOptions::default());

    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));
}

#[test]
fn testItDoesNotConsumeAGeneratorDiscardedByVerbosity() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let consumed = Arc::new(AtomicBool::new(false));
    let mut command = Command::new(Some("foo"), None).expect("command");
    let flag = Arc::clone(&consumed);
    command.set_code(Code::closure(move |_, output| {
        // (static function () use (&$consumed) { $consumed = true; yield 'bar'; })()
        let flag = Arc::clone(&flag);
        let mut generator = std::iter::once_with(move || {
            flag.store(true, Ordering::SeqCst);
            "bar".to_owned()
        });
        output.write_iterable(&mut generator, true, VERBOSITY_VERBOSE)?;

        Ok(0)
    }));

    let result = CommandTester::new(command)
        .run(PhpArray::new(), RunOptions::default())
        .expect("run");

    assert!(!consumed.load(Ordering::SeqCst));
    assert_eq!("", result.get_display(false));
}

#[track_caller]
fn assert_contains(expected: &str, display: &str) {
    assert!(display.contains(expected), "{expected:?} in {display:?}");
}

#[test]
fn testInvokableAsksAgainOnInvalidChoiceForMapInputProperty() {
    let display = execute_interactively(
        invokable_fixtures::typed_ask_choice_input_command(),
        &["yellow", "1", "abc", "3"],
    );

    assert_contains("Value \"yellow\" is invalid", &display);
    assert_contains("Value \"abc\" is invalid", &display);
    assert_contains("Color: green, count: 3", &display);
}

/// The displays of one tester executed with each of `inputs`.
fn executed_twice(function: Function, inputs: [&[&str]; 2]) -> [String; 2] {
    let mut tester = invokable_tester(function);
    inputs.map(|inputs| {
        tester.set_inputs(inputs.iter().copied());
        let options = ExecuteOptions {
            interactive: Some(true),
            ..ExecuteOptions::default()
        };
        let status = tester.execute(PhpArray::new(), options).expect("execute");
        assert_eq!(SUCCESS, status);
        tester.get_display(false).expect("display")
    })
}

#[test]
fn testInvokableWithReadonlyMapInputChoiceQuestion() {
    let [first, second] = executed_twice(
        invokable_fixtures::readonly_ask_choice_input_command(),
        [&["red"], &["green"]],
    );

    assert_contains("Color: red", &first);
    assert_contains("Color: green", &second);
}

#[test]
fn testInvokableAsksAgainOnInvalidAnswerToMapInputQuestion() {
    let display = execute_interactively(
        invokable_fixtures::typed_ask_input_command(),
        &["", "Alice", "abc", "3", "half", "1.5"],
    );

    let display = display.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_contains("The \"name\" argument requires a value.", &display);
    assert_contains(
        "The value \"abc\" is not valid for the \"count\" argument. Expected a value of type \"int\".",
        &display,
    );
    assert_contains(
        "The value \"half\" is not valid for the \"ratio\" argument. Expected a value of type \"float\".",
        &display,
    );
    assert_contains("Name: Alice, count: 3, ratio: 1.5", &display);
}

#[test]
fn testInvokableWithReadonlyMapInputQuestion() {
    let [first, second] = executed_twice(
        invokable_fixtures::readonly_ask_input_command(),
        [&["", "Alice"], &["Bob"]],
    );

    assert_contains("Name: Alice", &first);
    assert_contains("Name: Bob", &second);
}

/// `(new CommandTester($command))->run([], ...)` of a `foo` command with
/// this code; the display.
fn run_code(
    options: RunOptions,
    code: impl Fn(&mut Input, &mut dyn OutputInterface) -> Result<i64> + Send + Sync + 'static,
) -> String {
    let mut command = Command::new(Some("foo"), None).expect("command");
    command.set_code(Code::closure(code));
    let result = CommandTester::new(command)
        .run(PhpArray::new(), options)
        .expect("run");
    assert_eq!(SUCCESS, result.status_code);
    result.get_display(true)
}

/// `$output->section()` of a `ConsoleOutputInterface`.
fn section(output: &mut dyn OutputInterface) -> Result<ConsoleSectionOutput> {
    Ok(output.section()?.expect("a ConsoleOutputInterface"))
}

#[test]
fn testItCanTestACommandRenderingATable() {
    let display = run_code(RunOptions::default(), |input, output| {
        let mut io = SymfonyStyle::new(input, output)?;
        io.table(vec!["Name".into()], vec![Row::cells(["bar"])])?;
        io.definition_list(&[DefinitionItem::Pair("baz".into(), "qux".into())])?;

        Ok(0)
    });

    assert_contains("bar", &display);
    assert_contains("qux", &display);
}

#[test]
fn testItCanTestACommandOverwritingASection() {
    let overwrite = |_: &mut Input, output: &mut dyn OutputInterface| {
        let mut section = section(output)?;
        section.writeln("bar")?;
        section.overwrite(&["baz"])?;

        Ok(0)
    };

    assert_eq!("bar\nbaz\n", run_code(RunOptions::default(), overwrite));
    let decorated = RunOptions {
        decorated: Some(true),
        ..RunOptions::default()
    };
    assert_eq!("bar\n\x1b[1A\x1b[0Jbaz\n", run_code(decorated, overwrite));
}

#[test]
fn testItCanTestACommandOverwritingASectionAfterAQuestion() {
    let options = RunOptions {
        interactive_inputs: vec!["Bob".to_owned()],
        interactive: Some(true),
        decorated: Some(true),
        ..RunOptions::default()
    };
    let display = run_code(options, |input, output| {
        let mut section = section(output)?;
        let name = SymfonyStyle::new(input, &mut section)?.ask("Name?", None, None)?;
        let name = name.to_php_string().expect("a string");
        section.overwrite(&[&format!("Hello {}", name.to_string_lossy())])?;

        Ok(0)
    });

    assert!(display.ends_with("Hello Bob\n"), "{display:?}");
}

#[test]
fn testItCanTestACommandWritingToASectionWhenQuiet() {
    let options = RunOptions {
        verbosity: Some(VERBOSITY_QUIET),
        ..RunOptions::default()
    };
    let display = run_code(options, |_, output| {
        section(output)?.write_messages(&["bar"], true, VERBOSITY_QUIET)?;

        Ok(0)
    });

    assert_eq!("bar\n", display);
}
