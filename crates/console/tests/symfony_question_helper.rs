//! `SymfonyQuestionHelperTest`, with upstream's names and assertions.
//!
//! Upstream: symfony/console Tests/Helper/SymfonyQuestionHelperTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::helper::formatter_helper::FormatterHelper;
use php2rs_rustfony_console::helper::helper_set::{HelperInterface, HelperSet};
use php2rs_rustfony_console::helper::question_helper::QuestionHelper;
use php2rs_rustfony_console::helper::symfony_question_helper::SymfonyQuestionHelper;
use php2rs_rustfony_console::output::output::OutputInterface;
use php2rs_rustfony_console::question::question::Question;

use crate::question_helper::{
    Output, assert_equals, assert_same, choice, contents, create_output_interface,
    get_input_stream, heroes, is_invalid_argument, list, streamable,
};

fn symfony_helper_with_formatter() -> QuestionHelper {
    let helper = SymfonyQuestionHelper::new();
    helper.set_helper_set(&HelperSet::new(vec![(None, Arc::new(FormatterHelper))]));
    helper
}

/// `createOutputInterface()`: not decorated.
fn undecorated_output() -> Output {
    let mut output = create_output_interface();
    output.set_decorated(false);
    output
}

#[track_caller]
fn assert_output_contains(expected: &str, output: &mut Output) {
    let stream = contents(output);
    assert!(
        stream.contains(expected),
        "{stream:?} does not contain {expected:?}"
    );
}

#[track_caller]
fn assert_output_not_contains(unexpected: &str, output: &mut Output) {
    let stream = contents(output);
    assert!(
        !stream.contains(unexpected),
        "{stream:?} contains {unexpected:?}"
    );
}

#[test]
fn testAskChoice() {
    let question_helper = symfony_helper_with_formatter();

    let input_stream = get_input_stream("\n1\n  1  \nFabien\n1\nFabien\n1\n0,2\n 0 , 2  \n\n\n");

    let mut question = choice("What is your favorite superhero?", heroes(), "2");
    question.set_max_attempts(Some(1)).expect("attempts");
    // first answer is an empty answer, we're supposed to receive the default value
    let mut output = undecorated_output();
    assert_equals(
        "Spiderman",
        question_helper.ask(&streamable(&input_stream), &mut output, &question),
    );
    assert_output_contains("What is your favorite superhero? [Spiderman]", &mut output);

    let mut question = choice("What is your favorite superhero?", heroes(), Value::Null);
    question.set_max_attempts(Some(1)).expect("attempts");
    assert_equals(
        "Batman",
        question_helper.ask(
            &streamable(&input_stream),
            &mut undecorated_output(),
            &question,
        ),
    );
    assert_equals(
        "Batman",
        question_helper.ask(
            &streamable(&input_stream),
            &mut undecorated_output(),
            &question,
        ),
    );

    let mut question = choice("What is your favorite superhero?", heroes(), Value::Null);
    question.set_error_message("Input \"%s\" is not a superhero!");
    question.set_max_attempts(Some(2)).expect("attempts");
    let mut output = undecorated_output();
    assert_equals(
        "Batman",
        question_helper.ask(&streamable(&input_stream), &mut output, &question),
    );
    assert_output_contains("Input \"Fabien\" is not a superhero!", &mut output);

    let mut question = choice("What is your favorite superhero?", heroes(), "1");
    question.set_max_attempts(Some(1)).expect("attempts");
    let e = question_helper
        .ask(
            &streamable(&input_stream),
            &mut undecorated_output(),
            &question,
        )
        .expect_err("$this->fail()");
    assert!(is_invalid_argument(&e));
    assert_eq!("Value \"Fabien\" is invalid", e.message());

    let mut question = choice("What is your favorite superhero?", heroes(), Value::Null);
    question.set_max_attempts(Some(1)).expect("attempts");
    question.set_multiselect(true);

    assert_equals(
        list(&["Batman"]),
        question_helper.ask(
            &streamable(&input_stream),
            &mut undecorated_output(),
            &question,
        ),
    );
    assert_equals(
        list(&["Superman", "Spiderman"]),
        question_helper.ask(
            &streamable(&input_stream),
            &mut undecorated_output(),
            &question,
        ),
    );
    assert_equals(
        list(&["Superman", "Spiderman"]),
        question_helper.ask(
            &streamable(&input_stream),
            &mut undecorated_output(),
            &question,
        ),
    );

    let mut question = choice("What is your favorite superhero?", heroes(), "0,1");
    question.set_max_attempts(Some(1)).expect("attempts");
    question.set_multiselect(true);

    let mut output = undecorated_output();
    assert_equals(
        list(&["Superman", "Batman"]),
        question_helper.ask(&streamable(&input_stream), &mut output, &question),
    );
    assert_output_contains(
        "What is your favorite superhero? [Superman, Batman]",
        &mut output,
    );

    let mut question = choice("What is your favorite superhero?", heroes(), " 0 , 1 ");
    question.set_max_attempts(Some(1)).expect("attempts");
    question.set_multiselect(true);

    let mut output = undecorated_output();
    assert_equals(
        list(&["Superman", "Batman"]),
        question_helper.ask(&streamable(&input_stream), &mut output, &question),
    );
    assert_output_contains(
        "What is your favorite superhero? [Superman, Batman]",
        &mut output,
    );
}

#[test]
fn testAskChoiceWithChoiceValueAsDefault() {
    let question_helper = symfony_helper_with_formatter();
    let mut question = choice("What is your favorite superhero?", heroes(), "Batman");
    question.set_max_attempts(Some(1)).expect("attempts");

    let mut output = undecorated_output();
    assert_same(
        "Batman",
        question_helper.ask(
            &streamable(&get_input_stream("Batman\n")),
            &mut output,
            &question,
        ),
    );
    assert_output_contains("What is your favorite superhero? [Batman]", &mut output);
}

#[test]
fn testAskChoiceDefaultRendersFormatterTagsInsteadOfEscapingThem() {
    let question_helper = symfony_helper_with_formatter();

    let choices = list(&["<comment>Add new tag</comment>", "hello", "world"]);
    let mut question = choice("Select a tag", choices, 0);
    question.set_max_attempts(Some(1)).expect("attempts");

    let mut output = undecorated_output();
    assert_same(
        "<comment>Add new tag</comment>",
        question_helper.ask(&streamable(&get_input_stream("\n")), &mut output, &question),
    );
    // The default value in the brackets must match how the same choice is rendered
    // in the choices list below, instead of leaking its raw formatter markup.
    assert_output_contains("Select a tag [Add new tag]:", &mut output);
    assert_output_not_contains("[<comment>Add new tag</comment>]", &mut output);
}

#[test]
fn testAskMultiselectChoiceDefaultRendersFormatterTagsInsteadOfEscapingThem() {
    let question_helper = symfony_helper_with_formatter();

    let choices = list(&["<comment>Add new tag</comment>", "hello", "world"]);
    let mut question = choice("Select tags", choices, "0,1");
    question.set_multiselect(true);
    question.set_max_attempts(Some(1)).expect("attempts");

    let mut output = undecorated_output();
    let _ = question_helper.ask(&streamable(&get_input_stream("\n")), &mut output, &question);
    assert_output_contains("Select tags [Add new tag, hello]:", &mut output);
    assert_output_not_contains("[<comment>Add new tag</comment>, hello]", &mut output);
}

#[test]
fn testAskReturnsNullIfValidatorAllowsIt() {
    let question_helper = SymfonyQuestionHelper::new();
    let mut question = Question::new("What is your favorite superhero?", Value::Null);
    question.set_validator(Some(Arc::new(Ok)));
    let input = streamable(&get_input_stream("\n"));
    assert_same(
        Value::Null,
        question_helper.ask(&input, &mut undecorated_output(), &question),
    );
}

#[test]
fn testAskEscapeDefaultValue() {
    let helper = SymfonyQuestionHelper::new();
    let input = streamable(&get_input_stream("\\"));
    let mut output = undecorated_output();
    let _ = helper.ask(
        &input,
        &mut output,
        &Question::new("Can I have a backslash?", "\\"),
    );

    assert_output_contains("Can I have a backslash? [\\]", &mut output);
}

#[test]
fn testAskEscapeAndFormatLabel() {
    let helper = SymfonyQuestionHelper::new();
    let input = streamable(&get_input_stream("Foo\\Bar"));
    let mut output = undecorated_output();
    let _ = helper.ask(
        &input,
        &mut output,
        &Question::new(
            "Do you want to use Foo\\Bar <comment>or</comment> Foo\\Baz\\?",
            "Foo\\Baz",
        ),
    );

    assert_output_contains(
        "Do you want to use Foo\\Bar or Foo\\Baz\\? [Foo\\Baz]:",
        &mut output,
    );
}

#[test]
fn testLabelTrailingBackslash() {
    let helper = SymfonyQuestionHelper::new();
    let input = streamable(&get_input_stream("sure"));
    let mut output = undecorated_output();
    let _ = helper.ask(
        &input,
        &mut output,
        &Question::new("Question with a trailing \\", Value::Null),
    );

    assert_output_contains("Question with a trailing \\", &mut output);
}

#[test]
fn testAskThrowsExceptionOnMissingInput() {
    let error = SymfonyQuestionHelper::new()
        .ask(
            &streamable(&get_input_stream("")),
            &mut undecorated_output(),
            &Question::new("What's your name?", Value::Null),
        )
        .expect_err("RuntimeException");
    assert!(error.is_runtime());
    assert_eq!("Aborted.", error.message());
}

fn utf8_choices() -> PhpArray {
    let mut choices = PhpArray::new();
    choices.insert("foo", Value::from("foo"));
    choices.insert("żółw", Value::from("bar"));
    choices.insert("łabądź", Value::from("baz"));
    choices
}

#[test]
fn testChoiceQuestionPadding() {
    let choice_question = choice("qqq", utf8_choices(), Value::Null);

    let mut output = undecorated_output();
    let _ = SymfonyQuestionHelper::new().ask(
        &streamable(&get_input_stream("foo\n")),
        &mut output,
        &choice_question,
    );

    assert_output_contains(
        " qqq:\n  [foo   ] foo\n  [żółw  ] bar\n  [łabądź] baz\n >",
        &mut output,
    );
}

#[test]
fn testChoiceQuestionCustomPrompt() {
    let mut choice_question = choice("qqq", list(&["foo"]), Value::Null);
    choice_question.set_prompt(" >ccc> ");

    let mut output = undecorated_output();
    let _ = SymfonyQuestionHelper::new().ask(
        &streamable(&get_input_stream("foo\n")),
        &mut output,
        &choice_question,
    );

    assert_output_contains(" qqq:\n  [0] foo\n >ccc>", &mut output);
}

#[test]
fn testAskMultilineQuestionIncludesHelpText() {
    let expected = "Write an essay (press Ctrl+D to continue)";

    let mut question = Question::new("Write an essay", Value::Null);
    question.set_multiline(true);

    let helper = SymfonyQuestionHelper::new();
    let input = streamable(&get_input_stream("\\"));
    let mut output = undecorated_output();
    let _ = helper.ask(&input, &mut output, &question);

    assert_output_contains(expected, &mut output);
}

#[test]
fn testAskMultiselectChoiceWithChoiceValuesAsDefault() {
    let mut question = choice(
        "What is your favorite superhero?",
        heroes(),
        "Superman, Spiderman",
    );
    question.set_max_attempts(Some(1)).expect("attempts");
    question.set_multiselect(true);

    let mut output = undecorated_output();
    assert_equals(
        list(&["Superman", "Spiderman"]),
        symfony_helper_with_formatter().ask(
            &streamable(&get_input_stream("\n")),
            &mut output,
            &question,
        ),
    );
    assert_output_contains(
        "What is your favorite superhero? [Superman, Spiderman]",
        &mut output,
    );
}

#[test]
fn testAskChoiceDefaultWithATrailingBackslash() {
    let question = choice("Which drive?", list(&["C:\\", "D:\\"]), 0);
    let mut output = undecorated_output();
    SymfonyQuestionHelper::new()
        .ask(&streamable(&get_input_stream("\n")), &mut output, &question)
        .expect("ask");

    assert_output_contains("Which drive? [C:\\]:", &mut output);
}

#[test]
fn testAskMultiselectChoiceDefaultWithATrailingBackslash() {
    let mut question = choice("Which drives?", list(&["C:\\", "D:\\"]), "0,1");
    question.set_multiselect(true);
    let mut output = undecorated_output();
    SymfonyQuestionHelper::new()
        .ask(&streamable(&get_input_stream("\n")), &mut output, &question)
        .expect("ask");

    assert_output_contains("Which drives? [C:\\, D:\\]:", &mut output);
}

#[test]
fn testAskChoiceWithChoiceValueThatIsAlsoAKeyAsDefault() {
    let choices = PhpArray::list([1, 2, 4, 8].map(Value::Int));
    let mut question = choice("How many workers?", choices, 2);
    question.set_max_attempts(Some(1)).expect("attempts");

    let mut output = undecorated_output();
    assert_same(
        2,
        SymfonyQuestionHelper::new().ask(
            &streamable(&get_input_stream("\n")),
            &mut output,
            &question,
        ),
    );
    assert_output_contains("How many workers? [2]", &mut output);
}
