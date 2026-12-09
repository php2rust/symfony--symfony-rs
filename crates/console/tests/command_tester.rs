//! The `CommandTesterTest` tests of `setInputs()`, with upstream's names
//! and assertions. A command's code asks its helper set's `question`
//! helper, as upstream's `$command->getHelper('question')` does.
//!
//! Upstream: symfony/console Tests/Tester/CommandTesterTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_console::command::command::{Code, Command};
use symfony_console::exception::Result;
use symfony_console::helper::helper_set::HelperSet;
use symfony_console::helper::question_helper::QuestionHelper;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::question::question::Question;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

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
