//! `QuestionHelperTest`, with upstream's names and assertions.
//!
//! `createStreamableInputInterfaceMock()` is an `ArrayInput` with the
//! stream and interactivity the mock gives. The autocomplete tests need
//! `stty`, as upstream's do: they skip, with a note on stderr, when it is
//! not available (no terminal on standard input). They run one at a time,
//! since `disableStty()` is process-wide.
//!
//! Upstream: symfony/console Tests/Helper/QuestionHelperTest.php Tests/Helper/AbstractQuestionHelperTestCase.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::io::IsTerminal;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::{PhpArray, Value, stream};
use php2rs_rustfony_console::exception::{ConsoleError, Result};
use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
use php2rs_rustfony_console::helper::formatter_helper::FormatterHelper;
use php2rs_rustfony_console::helper::helper_set::{HelperInterface, HelperSet};
use php2rs_rustfony_console::helper::question_helper::QuestionHelper;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_stream::InputStream;
use php2rs_rustfony_console::output::output::{OutputInterface, StreamOutput, VERBOSITY_NORMAL};
use php2rs_rustfony_console::output::test_output::TestOutput;
use php2rs_rustfony_console::question::question::{Callback, Question};
use php2rs_rustfony_console::style::symfony_style::SymfonyStyle;
use php2rs_rustfony_console::terminal::Terminal;
use rstest::rstest;

/// `getInputStream($input)`.
pub(crate) fn get_input_stream(input: &str) -> InputStream {
    let stream = stream::fopen(b"php://memory", b"r+")
        .ok()
        .flatten()
        .expect("php://memory");
    stream::fwrite(&stream, input.as_bytes()).expect("fwrite");
    stream::rewind(&stream).expect("rewind");
    InputStream::Resource(stream)
}

/// `createStreamableInputInterfaceMock($stream, $interactive)`.
pub(crate) fn mock(stream: Option<&InputStream>, interactive: bool) -> Input {
    let mut input = Input::array(PhpArray::new(), None).expect("input");
    if let Some(stream) = stream {
        input.set_stream(stream.clone());
    }
    input.set_interactive(interactive);
    input
}

pub(crate) fn streamable(stream: &InputStream) -> Input {
    mock(Some(stream), true)
}

pub(crate) type Output = StreamOutput<Vec<u8>>;

/// `createOutputInterface()`.
pub(crate) fn create_output_interface() -> Output {
    StreamOutput::new(Vec::new(), false, VERBOSITY_NORMAL, None, None)
}

/// `rewind($output->getStream()); stream_get_contents(...)`.
pub(crate) fn contents(output: &mut Output) -> String {
    String::from_utf8_lossy(output.get_stream()).into_owned()
}

fn helper_with_formatter() -> QuestionHelper {
    let helper = QuestionHelper::new();
    helper.set_helper_set(&HelperSet::new(vec![(None, Arc::new(FormatterHelper))]));
    helper
}

pub(crate) fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|v| Value::from(*v)))
}

pub(crate) fn heroes() -> PhpArray {
    list(&["Superman", "Batman", "Spiderman"])
}

/// `assertEquals($expected, $actual)`.
#[track_caller]
pub(crate) fn assert_equals(expected: impl Into<Value>, actual: Result<Value>) {
    let expected = expected.into();
    let actual = actual.expect("an answer");
    assert!(
        loose_equals(&expected, &actual),
        "{actual:?} != {expected:?}"
    );
}

/// `assertSame($expected, $actual)`.
#[track_caller]
pub(crate) fn assert_same(expected: impl Into<Value>, actual: Result<Value>) {
    let expected = expected.into();
    let actual = actual.expect("an answer");
    assert!(expected.identical(&actual), "{actual:?} !== {expected:?}");
}

/// `catch (\InvalidArgumentException $e)`.
pub(crate) fn is_invalid_argument(error: &ConsoleError) -> bool {
    error.is_invalid_argument() || error.class() == "InvalidArgumentException"
}

static STTY: Mutex<()> = Mutex::new(());

/// `if (!Terminal::hasSttyAvailable()) $this->markTestSkipped(...)`;
/// the guard keeps the `stty` tests one at a time.
pub(crate) fn stty_or_skip() -> Option<MutexGuard<'static, ()>> {
    let guard = STTY.lock().unwrap_or_else(PoisonError::into_inner);
    if !Terminal::has_stty_available() {
        eprintln!("skipped: `stty` is required to test autocomplete functionality");
        return None;
    }
    Some(guard)
}

pub(crate) fn choice(question: &str, choices: PhpArray, default: impl Into<Value>) -> Question {
    Question::choice(question, choices, default).expect("choices")
}

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's test")]
fn testAskChoice() {
    let question_helper = helper_with_formatter();

    let input_stream = get_input_stream("\n1\n  1  \nFabien\n1\nFabien\n1\n0,2\n 0 , 2  \n\n\n");

    let mut question = choice("What is your favorite superhero?", heroes(), "2");
    question.set_max_attempts(Some(1)).expect("attempts");
    // first answer is an empty answer, we're supposed to receive the default value
    assert_equals(
        "Spiderman",
        question_helper.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );

    let mut question = choice("What is your favorite superhero?", heroes(), Value::Null);
    question.set_max_attempts(Some(1)).expect("attempts");
    assert_equals(
        "Batman",
        question_helper.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );
    assert_equals(
        "Batman",
        question_helper.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );

    let mut question = choice("What is your favorite superhero?", heroes(), Value::Null);
    question.set_error_message("Input \"%s\" is not a superhero!");
    question.set_max_attempts(Some(2)).expect("attempts");
    let mut output = create_output_interface();
    assert_equals(
        "Batman",
        question_helper.ask(&streamable(&input_stream), &mut output, &question),
    );

    assert!(contents(&mut output).contains("Input \"Fabien\" is not a superhero!"));

    let mut question = choice("What is your favorite superhero?", heroes(), "1");
    question.set_max_attempts(Some(1)).expect("attempts");
    let error = question_helper
        .ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        )
        .expect_err("$this->fail()");
    assert!(is_invalid_argument(&error));
    assert_eq!("Value \"Fabien\" is invalid", error.message());

    let mut question = choice("What is your favorite superhero?", heroes(), Value::Null);
    question.set_max_attempts(Some(1)).expect("attempts");
    question.set_multiselect(true);

    assert_equals(
        list(&["Batman"]),
        question_helper.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );
    assert_equals(
        list(&["Superman", "Spiderman"]),
        question_helper.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );
    assert_equals(
        list(&["Superman", "Spiderman"]),
        question_helper.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );

    let mut question = choice("What is your favorite superhero?", heroes(), "0,1");
    question.set_max_attempts(Some(1)).expect("attempts");
    question.set_multiselect(true);

    assert_equals(
        list(&["Superman", "Batman"]),
        question_helper.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );

    let mut question = choice("What is your favorite superhero?", heroes(), " 0 , 1 ");
    question.set_max_attempts(Some(1)).expect("attempts");
    question.set_multiselect(true);

    assert_equals(
        list(&["Superman", "Batman"]),
        question_helper.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );

    let question = choice("What is your favorite superhero?", heroes(), 0);
    // We are supposed to get the default value since we are not in interactive mode
    assert_equals(
        "Superman",
        question_helper.ask(
            &mock(Some(&input_stream), true),
            &mut create_output_interface(),
            &question,
        ),
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's test")]
fn testAskChoiceNonInteractive() {
    let question_helper = helper_with_formatter();
    let input_stream = get_input_stream("\n1\n  1  \nFabien\n1\nFabien\n1\n0,2\n 0 , 2  \n\n\n");
    let non_interactive = || mock(Some(&input_stream), false);

    let question = choice("What is your favorite superhero?", heroes(), "0");

    assert_same(
        "Superman",
        question_helper.ask(
            &non_interactive(),
            &mut create_output_interface(),
            &question,
        ),
    );

    let question = choice("What is your favorite superhero?", heroes(), "Batman");
    assert_same(
        "Batman",
        question_helper.ask(
            &non_interactive(),
            &mut create_output_interface(),
            &question,
        ),
    );

    let question = choice("What is your favorite superhero?", heroes(), Value::Null);
    assert_same(
        Value::Null,
        question_helper.ask(
            &non_interactive(),
            &mut create_output_interface(),
            &question,
        ),
    );

    let mut question = choice("What is your favorite superhero?", heroes(), "0");
    question.set_validator(None);
    assert_same(
        "Superman",
        question_helper.ask(
            &non_interactive(),
            &mut create_output_interface(),
            &question,
        ),
    );

    let question = choice("What is your favorite superhero?", heroes(), Value::Null);
    if let Err(e) = question_helper.ask(
        &non_interactive(),
        &mut create_output_interface(),
        &question,
    ) {
        assert!(is_invalid_argument(&e));
        assert_eq!("Value \"\" is invalid", e.message());
    }

    let mut question = choice("Who are your favorite superheros?", heroes(), "0, 1");
    question.set_multiselect(true);
    assert_same(
        list(&["Superman", "Batman"]),
        question_helper.ask(
            &non_interactive(),
            &mut create_output_interface(),
            &question,
        ),
    );

    let mut question = choice("Who are your favorite superheros?", heroes(), "0, 1");
    question.set_multiselect(true);
    question.set_validator(None);
    assert_same(
        list(&["Superman", "Batman"]),
        question_helper.ask(
            &non_interactive(),
            &mut create_output_interface(),
            &question,
        ),
    );

    let mut question = choice("Who are your favorite superheros?", heroes(), "0, Batman");
    question.set_multiselect(true);
    assert_same(
        list(&["Superman", "Batman"]),
        question_helper.ask(
            &non_interactive(),
            &mut create_output_interface(),
            &question,
        ),
    );

    let mut question = choice("Who are your favorite superheros?", heroes(), Value::Null);
    question.set_multiselect(true);
    assert_same(
        Value::Null,
        question_helper.ask(
            &non_interactive(),
            &mut create_output_interface(),
            &question,
        ),
    );

    let mut choices = PhpArray::new();
    choices.insert("a", Value::from("Batman"));
    choices.insert("b", Value::from("Superman"));
    let question = choice("Who are your favorite superheros?", choices, "a");
    let actual = question_helper.ask(
        &mock(None, false),
        &mut create_output_interface(),
        &question,
    );
    assert!(
        Value::from("a").identical(&actual.expect("answer")),
        "ChoiceQuestion validator returns the key if it's a string"
    );

    let mut question = choice("Who are your favorite superheros?", heroes(), "");
    question.set_multiselect(true);
    if let Err(e) = question_helper.ask(
        &non_interactive(),
        &mut create_output_interface(),
        &question,
    ) {
        assert!(is_invalid_argument(&e));
        assert_eq!("Value \"\" is invalid", e.message());
    }
}

#[test]
fn testAsk() {
    let dialog = QuestionHelper::new();

    let input_stream = get_input_stream("\n8AM\n");

    let question = Question::new("What time is it?", "2PM");
    assert_equals(
        "2PM",
        dialog.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );

    let question = Question::new("What time is it?", "2PM");
    let mut output = create_output_interface();
    assert_equals(
        "8AM",
        dialog.ask(&streamable(&input_stream), &mut output, &question),
    );

    assert_eq!("What time is it?", contents(&mut output));
}

#[test]
fn testAskNonTrimmed() {
    let dialog = QuestionHelper::new();

    let input_stream = get_input_stream(" 8AM ");

    let mut question = Question::new("What time is it?", "2PM");
    question.set_trimmable(false);
    let mut output = create_output_interface();
    assert_equals(
        " 8AM ",
        dialog.ask(&streamable(&input_stream), &mut output, &question),
    );

    assert_eq!("What time is it?", contents(&mut output));
}

#[test]
fn testAskTimeout() {
    // Upstream reads its own STDIN, a terminal in the `tty` group's runs.
    if !std::io::stdin().is_terminal() {
        eprintln!("skipped: STDIN is not a terminal");
        return;
    }
    let dialog = QuestionHelper::new();

    let mut question = Question::new("What is your name?", Value::Null);
    question.set_timeout(Some(1));

    let start_time = Instant::now();
    let result = dialog.ask(
        &mock(Some(&InputStream::Stdin), true),
        &mut create_output_interface(),
        &question,
    );
    let elapsed_time = start_time.elapsed();
    assert!(
        elapsed_time.as_secs_f64() >= 1.0,
        "The question should timeout after 1 second"
    );
    assert_eq!(
        ConsoleError::MissingInput("Timed out after waiting for input for 1 second.".to_owned()),
        result.expect_err("MissingInputException")
    );
}

#[test]
fn testAskTimeoutWithIncompatibleStream() {
    let dialog = QuestionHelper::new();
    let input_stream = get_input_stream("");

    let mut question = Question::new("What is your name?", Value::Null);
    question.set_timeout(Some(1));

    let start_time = Instant::now();
    let result = dialog.ask(
        &streamable(&input_stream),
        &mut create_output_interface(),
        &question,
    );
    let elapsed_time = start_time.elapsed();
    assert!(
        elapsed_time.as_secs_f64() < 1.0,
        "Question should not wait for input on a non-interactive stream"
    );
    assert_eq!(
        ConsoleError::MissingInput("Aborted.".to_owned()),
        result.expect_err("MissingInputException")
    );
}

fn bundles(question: &mut Question, values: &[&str]) {
    question
        .set_autocompleter_values(&Value::Array(list(values)))
        .expect("values");
}

#[test]
fn testAskWithAutocomplete() {
    let Some(_stty) = stty_or_skip() else { return };

    // Acm<NEWLINE>
    // Ac<BACKSPACE><BACKSPACE>s<TAB>Test<NEWLINE>
    // <NEWLINE>
    // <UP ARROW><UP ARROW><UP ARROW><NEWLINE>
    // <UP ARROW><UP ARROW><UP ARROW><UP ARROW><UP ARROW><UP ARROW><UP ARROW><TAB>Test<NEWLINE>
    // <DOWN ARROW><NEWLINE>
    // S<BACKSPACE><BACKSPACE><DOWN ARROW><DOWN ARROW><NEWLINE>
    // F00<BACKSPACE><BACKSPACE>oo<TAB><NEWLINE>
    // F⭐<TAB><BACKSPACE><BACKSPACE>⭐<TAB><NEWLINE>
    let input_stream = get_input_stream(
        "Acm\nAc\x7f\x7fs\tTest\n\n\x1b[A\x1b[A\x1b[A\n\x1b[A\x1b[A\x1b[A\x1b[A\x1b[A\x1b[A\x1b[A\tTest\n\x1b[B\nS\x7f\x7f\x1b[B\x1b[B\nF00\x7f\x7foo\t\nF⭐\t\x7f\x7f⭐\t\n",
    );

    let dialog = helper_with_formatter();

    let mut question = Question::new("Please select a bundle", "FrameworkBundle");
    bundles(
        &mut question,
        &[
            "AcmeDemoBundle",
            "AsseticBundle",
            "SecurityBundle",
            "FooBundle",
            "F⭐Y",
        ],
    );

    for expected in [
        "AcmeDemoBundle",
        "AsseticBundleTest",
        "FrameworkBundle",
        "SecurityBundle",
        "FooBundleTest",
        "AcmeDemoBundle",
        "AsseticBundle",
        "FooBundle",
        "F⭐Y",
    ] {
        assert_equals(
            expected,
            dialog.ask(
                &streamable(&input_stream),
                &mut create_output_interface(),
                &question,
            ),
        );
    }
}

#[test]
fn testAskWithAutocompleteIgnoresParameterizedEscapeSequences() {
    let Some(_stty) = stty_or_skip() else { return };

    // Zzz<DELETE><NEWLINE>
    // Zzz<PAGE UP><NEWLINE>
    // Zzz<CTRL+LEFT><NEWLINE>
    let input_stream =
        get_input_stream("Zzz\x1b[3~\nZzz\x1b[5~\nZzz\x1b[1;5D\n\x1b[200~pasted\x1b[201~\n");

    let dialog = helper_with_formatter();

    let mut question = Question::new("Please select a bundle", "FrameworkBundle");
    bundles(
        &mut question,
        &[
            "AcmeDemoBundle",
            "AsseticBundle",
            "SecurityBundle",
            "FooBundle",
        ],
    );

    for answer in ["Zzz", "Zzz", "Zzz", "pasted"] {
        assert_same(
            answer,
            dialog.ask(
                &streamable(&input_stream),
                &mut create_output_interface(),
                &question,
            ),
        );
    }
}

#[test]
fn testAskWithAutocompleteTrimmable() {
    let Some(_stty) = stty_or_skip() else { return };

    // Acm<NEWLINE>
    // Ac<BACKSPACE><BACKSPACE>s<TAB>Test<NEWLINE>
    // <NEWLINE>
    // <UP ARROW><UP ARROW><NEWLINE>
    // <UP ARROW><UP ARROW><UP ARROW><UP ARROW><UP ARROW><TAB>Test<NEWLINE>
    // <DOWN ARROW><NEWLINE>
    // S<BACKSPACE><BACKSPACE><DOWN ARROW><DOWN ARROW><NEWLINE>
    // F00<BACKSPACE><BACKSPACE>oo<TAB><NEWLINE>
    let input_stream = get_input_stream(
        "Acm\nAc\x7f\x7fs\tTest\n\n\x1b[A\x1b[A\n\x1b[A\x1b[A\x1b[A\x1b[A\x1b[A\tTest\n\x1b[B\nS\x7f\x7f\x1b[B\x1b[B\nF00\x7f\x7foo\t\n",
    );

    let dialog = helper_with_formatter();

    let mut question = Question::new("Please select a bundle", "FrameworkBundle");
    bundles(
        &mut question,
        &[
            "AcmeDemoBundle ",
            "AsseticBundle",
            " SecurityBundle ",
            "FooBundle",
        ],
    );
    question.set_trimmable(false);

    for expected in [
        "AcmeDemoBundle ",
        "AsseticBundleTest",
        "FrameworkBundle",
        " SecurityBundle ",
        "FooBundleTest",
        "AcmeDemoBundle ",
        "AsseticBundle",
        "FooBundle",
    ] {
        assert_equals(
            expected,
            dialog.ask(
                &streamable(&input_stream),
                &mut create_output_interface(),
                &question,
            ),
        );
    }
}

#[test]
fn testAskWithAutocompleteCallback() {
    let Some(_stty) = stty_or_skip() else { return };

    // Po<TAB>Cr<TAB>P<DOWN ARROW><DOWN ARROW><NEWLINE>
    let input_stream = get_input_stream("Pa\x7f\x7fo\tCr\tP\x1b[A\x1b[A\n");

    let dialog = helper_with_formatter();

    let mut question = Question::new("What's for dinner?", Value::Null);

    // A simple test callback - return an array containing the words the
    // user has already completed, suffixed with all known words.
    //
    // Eg: If the user inputs "Potato C", the return will be:
    //
    //     ["Potato Carrot ", "Potato Creme ", "Potato Curry ", ...]
    //
    // No effort is made to avoid irrelevant suggestions, as this is handled
    // by the autocomplete function.
    let callback = Arc::new(|input: &[u8]| {
        let known_words = [
            "Carrot", "Creme", "Curry", "Parsnip", "Pie", "Potato", "Tart",
        ];
        let mut input_words: Vec<&[u8]> = input.split(|&b| b == b' ').collect();
        input_words.pop();
        let suggestion_base = if input_words.is_empty() {
            Vec::new()
        } else {
            let mut base = input_words.join(&b' ');
            base.push(b' ');
            base
        };

        Ok(PhpArray::list(known_words.iter().map(|word| {
            let mut suggestion = suggestion_base.clone();
            suggestion.extend(word.as_bytes());
            suggestion.push(b' ');
            Value::string(suggestion)
        })))
    });

    question
        .set_autocompleter_callback(Some(callback))
        .expect("callback");

    assert_same(
        "Potato Creme Pie",
        dialog.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );
}

fn non_sequential() -> PhpArray {
    let mut choices = PhpArray::new();
    choices.insert(1, Value::from("AcmeDemoBundle"));
    choices.insert(4, Value::from("AsseticBundle"));
    choices
}

#[test]
fn testAskWithAutocompleteWithNonSequentialKeys() {
    let Some(_stty) = stty_or_skip() else { return };

    // <UP ARROW><UP ARROW><NEWLINE><DOWN ARROW><DOWN ARROW><NEWLINE>
    let input_stream = get_input_stream("\x1b[A\x1b[A\n\x1b[B\x1b[B\n");

    let dialog = helper_with_formatter();

    let mut question = choice("Please select a bundle", non_sequential(), Value::Null);
    question.set_max_attempts(Some(1)).expect("attempts");

    assert_equals(
        "AcmeDemoBundle",
        dialog.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );
    assert_equals(
        "AsseticBundle",
        dialog.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );
}

#[test]
fn testAskWithAutocompleteWithExactMatch() {
    let Some(_stty) = stty_or_skip() else { return };

    let input_stream = get_input_stream("b\n");

    let mut possible_choices = PhpArray::new();
    possible_choices.insert("a", Value::from("berlin"));
    possible_choices.insert("b", Value::from("copenhagen"));
    possible_choices.insert("c", Value::from("amsterdam"));

    let dialog = helper_with_formatter();

    let mut question = choice("Please select a city", possible_choices, Value::Null);
    question.set_max_attempts(Some(1)).expect("attempts");

    assert_same(
        "b",
        dialog.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );
}

#[test]
fn testAskWithAutocompleteWithMultiByteCharacter() {
    let Some(_stty) = stty_or_skip() else { return };

    // getInputs(): 1 to 4 bytes characters
    for character in ["$", "¢", "€", "𐍈"] {
        let input_stream = get_input_stream(&format!("{character}\n"));

        let mut possible_choices = PhpArray::new();
        possible_choices.insert("$", Value::from("1 byte character"));
        possible_choices.insert("¢", Value::from("2 bytes character"));
        possible_choices.insert("€", Value::from("3 bytes character"));
        possible_choices.insert("𐍈", Value::from("4 bytes character"));

        let dialog = helper_with_formatter();

        let mut question = choice("Please select a character", possible_choices, Value::Null);
        question.set_max_attempts(Some(1)).expect("attempts");

        assert_same(
            character,
            dialog.ask(
                &streamable(&input_stream),
                &mut create_output_interface(),
                &question,
            ),
        );
    }
}

#[test]
fn testAutocompleteWithSpaceAfterPartialMatch() {
    let Some(_stty) = stty_or_skip() else { return };

    // a<SPACE><TAB><NEWLINE>
    let input_stream = get_input_stream("a \t\n");

    let dialog = helper_with_formatter();

    let mut question = choice(
        "Please select a choice",
        list(&["a test", "another choice"]),
        Value::Null,
    );
    question.set_max_attempts(Some(1)).expect("attempts");

    assert_same(
        "a test",
        dialog.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );
}

#[test]
fn testAutocompleteWithTrailingBackslash() {
    let Some(_stty) = stty_or_skip() else { return };

    let input_stream = get_input_stream("E");

    let dialog = helper_with_formatter();

    let mut question = Question::new("", Value::Null);
    let expected_completion = "ExampleNamespace\\";
    bundles(&mut question, &[expected_completion]);

    let mut output = create_output_interface();
    let _ = dialog.ask(&streamable(&input_stream), &mut output, &question);

    let actual_output = contents(&mut output);

    // Shell control (esc) sequences are not so important: we only care that
    // <hl> tag is interpreted correctly and replaced
    let important_actual_output = actual_output
        .replace("\x1b7", "") // Save cursor position
        .replace("\x1b8", "") // Restore cursor position
        .replace("\x1b[K", ""); // Clear line from cursor till the end

    // Remove colors (e.g. "\033[30m", "\033[31;41m")
    let colors = fancy_regex::Regex::new("\x1b\\[\\d+(;\\d+)?m").expect("regex");
    let important_actual_output = colors.replace_all(&important_actual_output, "");

    assert_eq!(expected_completion, important_actual_output);
}

#[test]
fn testAskHiddenResponse() {
    let dialog = QuestionHelper::new();

    let mut question = Question::new("What time is it?", Value::Null);
    question.set_hidden(true).expect("hidden");

    assert_equals(
        "8AM",
        dialog.ask(
            &streamable(&get_input_stream("8AM\n")),
            &mut create_output_interface(),
            &question,
        ),
    );
}

#[test]
fn testAskHiddenResponseNotTrimmed() {
    let dialog = QuestionHelper::new();

    let mut question = Question::new("What time is it?", Value::Null);
    question.set_hidden(true).expect("hidden");
    question.set_trimmable(false);

    assert_equals(
        " 8AM\n",
        dialog.ask(
            &streamable(&get_input_stream(" 8AM\n")),
            &mut create_output_interface(),
            &question,
        ),
    );
}

fn essay() -> Question {
    let mut question = Question::new("Write an essay", Value::Null);
    question.set_multiline(true);
    question
}

#[test]
fn testAskMultilineResponseWithEOF() {
    let essay_text = "Lorem ipsum dolor sit amet, consectetur adipiscing elit. Pellentesque pretium lectus quis suscipit porttitor. Sed pretium bibendum vestibulum.\n\nEtiam accumsan, justo vitae imperdiet aliquet, neque est sagittis mauris, sed interdum massa leo id leo.\n\nAliquam rhoncus, libero ac blandit convallis, est sapien hendrerit nulla, vitae aliquet tellus orci a odio. Aliquam gravida ante sit amet massa lacinia, ut condimentum purus venenatis.\n\nVivamus et erat dictum, euismod neque in, laoreet odio. Aenean vitae tellus at leo vestibulum auctor id eget urna.";

    let response = get_input_stream(essay_text);

    let dialog = QuestionHelper::new();

    assert_same(
        essay_text,
        dialog.ask(
            &streamable(&response),
            &mut create_output_interface(),
            &essay(),
        ),
    );
}

#[test]
fn testAskMultilineResponseWithSingleNewline() {
    let response = get_input_stream("\n");

    let dialog = QuestionHelper::new();

    assert_same(
        Value::Null,
        dialog.ask(
            &streamable(&response),
            &mut create_output_interface(),
            &essay(),
        ),
    );
}

#[test]
fn testAskMultilineResponseWithDataAfterNewline() {
    let response = get_input_stream("\nthis is text");

    let dialog = QuestionHelper::new();

    assert_same(
        Value::Null,
        dialog.ask(
            &streamable(&response),
            &mut create_output_interface(),
            &essay(),
        ),
    );
}

#[test]
fn testAskMultilineResponseWithMultipleNewlinesAtEnd() {
    let response = get_input_stream("This is a body\n\n");

    let dialog = QuestionHelper::new();

    assert_same(
        "This is a body",
        dialog.ask(
            &streamable(&response),
            &mut create_output_interface(),
            &essay(),
        ),
    );
}

#[test]
fn testAskMultilineResponseWithWithCursorInMiddleOfSeekableInputStream() {
    let response = get_input_stream("This\nis\nsome\ninput");
    response.fseek(8).expect("fseek");

    let dialog = QuestionHelper::new();

    assert_same(
        "some\ninput",
        dialog.ask(
            &streamable(&response),
            &mut create_output_interface(),
            &essay(),
        ),
    );
    assert_eq!(Some(18), response.ftell().expect("ftell"));
}

#[test]
fn testAskConfirmation() {
    // getAskConfirmationData()
    for (question, expected, default) in [
        ("", true, true),
        ("", false, false),
        ("y", true, true),
        ("yes", true, true),
        ("n", false, true),
        ("no", false, true),
    ] {
        let dialog = QuestionHelper::new();

        let input_stream = get_input_stream(&format!("{question}\n"));
        let question = Question::confirmation("Do you like French fries?", default, None);
        let actual = dialog
            .ask(
                &streamable(&input_stream),
                &mut create_output_interface(),
                &question,
            )
            .expect("answer");
        assert!(
            loose_equals(&Value::Bool(expected), &actual),
            "confirmation question should {}",
            if expected { "pass" } else { "cancel" }
        );
    }
}

#[test]
fn testAskConfirmationWithCustomTrueAnswer() {
    let dialog = QuestionHelper::new();

    let input_stream = get_input_stream("j\ny\n");
    let question = Question::confirmation("Do you like French fries?", false, Some("/^(j|y)/i"));
    assert_same(
        true,
        dialog.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );
    let question = Question::confirmation("Do you like French fries?", false, Some("/^(j|y)/i"));
    assert_same(
        true,
        dialog.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );
}

#[test]
fn testAskAndValidate() {
    let dialog = helper_with_formatter();

    let error = "This is not a color!";
    let validator: Callback = Arc::new(move |color: Value| {
        if !["white", "black"]
            .iter()
            .any(|c| Value::from(*c).identical(&color))
        {
            return Err(ConsoleError::Other {
                class: "InvalidArgumentException".to_owned(),
                message: error.to_owned(),
            });
        }

        Ok(color)
    });

    let mut question = Question::new("What color was the white horse of Henry IV?", "white");
    question.set_validator(Some(validator));
    question.set_max_attempts(Some(2)).expect("attempts");

    let input_stream = get_input_stream("\nblack\n");
    assert_equals(
        "white",
        dialog.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );
    assert_equals(
        "black",
        dialog.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        ),
    );

    let e = dialog
        .ask(
            &streamable(&get_input_stream("green\nyellow\norange\n")),
            &mut create_output_interface(),
            &question,
        )
        .expect_err("$this->fail()");
    assert!(is_invalid_argument(&e));
    assert_eq!(error, e.message());
}

#[test]
fn testSelectChoiceFromSimpleChoices() {
    // simpleAnswerProvider()
    let cases: [(&str, &str); 6] = [
        ("0", "My environment 1"),
        ("1", "My environment 2"),
        ("2", "My environment 3"),
        ("My environment 1", "My environment 1"),
        ("My environment 2", "My environment 2"),
        ("My environment 3", "My environment 3"),
    ];
    for (provided_answer, expected_value) in cases {
        let possible_choices = list(&["My environment 1", "My environment 2", "My environment 3"]);

        let dialog = helper_with_formatter();

        let mut question = choice(
            "Please select the environment to load",
            possible_choices,
            Value::Null,
        );
        question.set_max_attempts(Some(1)).expect("attempts");
        let answer = dialog.ask(
            &streamable(&get_input_stream(&format!("{provided_answer}\n"))),
            &mut create_output_interface(),
            &question,
        );

        assert_same(expected_value, answer);
    }
}

#[test]
fn testSpecialCharacterChoiceFromMultipleChoiceList() {
    // specialCharacterInMultipleChoice()
    let cases: [(&str, &[&str]); 2] = [(".", &["."]), ("., src", &[".", "src"])];
    for (provided_answer, expected_value) in cases {
        let possible_choices = list(&[".", "src"]);

        let dialog = helper_with_formatter();
        let input_stream = get_input_stream(&format!("{provided_answer}\n"));

        let mut question = choice("Please select the directory", possible_choices, Value::Null);
        question.set_max_attempts(Some(1)).expect("attempts");
        question.set_multiselect(true);
        let answer = dialog.ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        );

        assert_same(list(expected_value), answer);
    }
}

fn environments(second: &str) -> PhpArray {
    let mut choices = PhpArray::new();
    choices.insert("env_1", Value::from(second));
    choices.insert("env_2", Value::from("My environment"));
    choices.insert("env_3", Value::from("My environment"));
    choices
}

#[test]
fn testSelectChoiceFromChoiceList() {
    // answerProvider()
    for (provided_answer, expected_value) in [
        ("env_1", "env_1"),
        ("env_2", "env_2"),
        ("env_3", "env_3"),
        ("My environment 1", "env_1"),
    ] {
        let dialog = helper_with_formatter();

        let mut question = choice(
            "Please select the environment to load",
            environments("My environment 1"),
            Value::Null,
        );
        question.set_max_attempts(Some(1)).expect("attempts");
        let answer = dialog.ask(
            &streamable(&get_input_stream(&format!("{provided_answer}\n"))),
            &mut create_output_interface(),
            &question,
        );

        assert_same(expected_value, answer);
    }
}

#[test]
fn testAmbiguousChoiceFromChoicelist() {
    let dialog = helper_with_formatter();

    let mut question = choice(
        "Please select the environment to load",
        environments("My first environment"),
        Value::Null,
    );
    question.set_max_attempts(Some(1)).expect("attempts");

    let error = dialog
        .ask(
            &streamable(&get_input_stream("My environment\n")),
            &mut create_output_interface(),
            &question,
        )
        .expect_err("InvalidArgumentException");
    assert!(is_invalid_argument(&error));
    assert_eq!(
        "The provided answer is ambiguous. Value should be one of \"env_2\" or \"env_3\".",
        error.message()
    );
}

#[test]
fn testNoInteraction() {
    let dialog = QuestionHelper::new();
    let question = Question::new("Do you have a job?", "not yet");
    assert_equals(
        "not yet",
        dialog.ask(
            &mock(None, false),
            &mut create_output_interface(),
            &question,
        ),
    );
}

/// A mock output that records its `writeln()` calls.
struct WritelnRecorder {
    formatter: OutputFormatter,
    writeln: Vec<Vec<String>>,
}

impl OutputInterface for WritelnRecorder {
    fn write_messages(&mut self, messages: &[&str], newline: bool, _options: i64) -> Result<()> {
        if newline {
            self.writeln
                .push(messages.iter().map(|m| (*m).to_owned()).collect());
        }
        Ok(())
    }

    fn set_verbosity(&mut self, _level: i64) {}

    fn get_verbosity(&self) -> i64 {
        VERBOSITY_NORMAL
    }

    fn set_decorated(&mut self, _decorated: bool) {}

    fn is_decorated(&self) -> bool {
        false
    }

    fn set_formatter(&mut self, formatter: OutputFormatter) {
        self.formatter = formatter;
    }

    fn get_formatter(&mut self) -> &mut OutputFormatter {
        &mut self.formatter
    }
}

#[test]
fn testChoiceOutputFormattingQuestionForUtf8Keys() {
    let question = "Lorem ipsum?";
    let mut possible_choices = PhpArray::new();
    possible_choices.insert("foo", Value::from("foo"));
    possible_choices.insert("żółw", Value::from("bar"));
    possible_choices.insert("łabądź", Value::from("baz"));
    let output_shown = vec![
        question.to_owned(),
        "  [<info>foo   </info>] foo".to_owned(),
        "  [<info>żółw  </info>] bar".to_owned(),
        "  [<info>łabądź</info>] baz".to_owned(),
    ];
    let mut output = WritelnRecorder {
        formatter: OutputFormatter::default(),
        writeln: Vec::new(),
    };

    let dialog = helper_with_formatter();

    let question = choice(question, possible_choices, "foo");
    let _ = dialog.ask(&streamable(&get_input_stream("\n")), &mut output, &question);

    // ->expects($this->once())->method('writeln')->with($this->equalTo($outputShown))
    assert_eq!(vec![output_shown], output.writeln);
}

#[test]
fn testAskThrowsExceptionOnMissingInput() {
    let error = QuestionHelper::new()
        .ask(
            &streamable(&get_input_stream("")),
            &mut create_output_interface(),
            &Question::new("What's your name?", Value::Null),
        )
        .expect_err("MissingInputException");
    assert_eq!(ConsoleError::MissingInput("Aborted.".to_owned()), error);
}

#[test]
fn testAskThrowsExceptionOnMissingInputForChoiceQuestion() {
    // The choices' autocompleter reads keypresses only with `stty` (the
    // test is in upstream's `tty` group); without it the message is
    // "Aborted.".
    let Some(_stty) = stty_or_skip() else { return };
    let error = QuestionHelper::new()
        .ask(
            &streamable(&get_input_stream("")),
            &mut create_output_interface(),
            &choice("Choice", list(&["a", "b"]), Value::Null),
        )
        .expect_err("MissingInputException");
    assert!(matches!(&error, ConsoleError::MissingInput(_)));
    assert!(
        error.message().contains("Aborted while asking: Choice"),
        "{error:?}"
    );
}

#[test]
fn testAskThrowsExceptionOnMissingInputWithValidator() {
    let dialog = QuestionHelper::new();

    let mut question = Question::new("What's your name?", Value::Null);
    question.set_validator(Some(Arc::new(|value: Value| {
        if !value.is_truthy() {
            return Err(ConsoleError::Other {
                class: "Exception".to_owned(),
                message: "A value is required.".to_owned(),
            });
        }
        Ok(Value::Null)
    })));

    let error = dialog
        .ask(
            &streamable(&get_input_stream("")),
            &mut create_output_interface(),
            &question,
        )
        .expect_err("MissingInputException");
    assert_eq!(ConsoleError::MissingInput("Aborted.".to_owned()), error);
}

#[test]
fn testValidatorExceptionPropagatesOnEmptyInput() {
    let dialog = QuestionHelper::new();

    let mut question = Question::new("What's your name?", Value::Null);
    question.set_validator(Some(Arc::new(|value: Value| {
        if value.identical(&Value::from("")) || value.is_null() {
            return Err(ConsoleError::Other {
                class: "InvalidArgumentException".to_owned(),
                message: "A value is required.".to_owned(),
            });
        }

        Ok(value)
    })));

    // Simulate setInputs(['']), which writes "\n" to the stream then EOF
    let error = dialog
        .ask(
            &streamable(&get_input_stream("\n")),
            &mut create_output_interface(),
            &question,
        )
        .expect_err("InvalidArgumentException");
    assert!(is_invalid_argument(&error));
    assert_eq!("A value is required.", error.message());
}

#[test]
fn testEmptyChoices() {
    let error =
        Question::choice("Question", PhpArray::new(), "irrelevant").expect_err("LogicException");
    assert_eq!("LogicException", error.class());
    assert_eq!(
        "Choice question must have at least 1 choice available.",
        error.message()
    );
}

#[test]
fn testTraversableAutocomplete() {
    let Some(_stty) = stty_or_skip() else { return };

    // Acm<NEWLINE>
    // Ac<BACKSPACE><BACKSPACE>s<TAB>Test<NEWLINE>
    // <NEWLINE>
    // <UP ARROW><UP ARROW><NEWLINE>
    // <UP ARROW><UP ARROW><UP ARROW><UP ARROW><UP ARROW><TAB>Test<NEWLINE>
    // <DOWN ARROW><NEWLINE>
    // S<BACKSPACE><BACKSPACE><DOWN ARROW><DOWN ARROW><NEWLINE>
    // F00<BACKSPACE><BACKSPACE>oo<TAB><NEWLINE>
    let input_stream = get_input_stream(
        "Acm\nAc\x7f\x7fs\tTest\n\n\x1b[A\x1b[A\n\x1b[A\x1b[A\x1b[A\x1b[A\x1b[A\tTest\n\x1b[B\nS\x7f\x7f\x1b[B\x1b[B\nF00\x7f\x7foo\t\n",
    );

    let dialog = helper_with_formatter();

    let mut question = Question::new("Please select a bundle", "FrameworkBundle");
    // new AutocompleteValues([...]): an \IteratorAggregate over an ArrayIterator
    let mut values = PhpArray::new();
    values.insert("irrelevant", Value::from("AcmeDemoBundle"));
    for value in ["AsseticBundle", "SecurityBundle", "FooBundle"] {
        values.push(Value::from(value)).expect("push");
    }
    question
        .set_autocompleter_values(&Value::new_object(ArrayIterator::new(values)))
        .expect("values");

    for expected in [
        "AcmeDemoBundle",
        "AsseticBundleTest",
        "FrameworkBundle",
        "SecurityBundle",
        "FooBundleTest",
        "AcmeDemoBundle",
        "AsseticBundle",
        "FooBundle",
    ] {
        assert_equals(
            expected,
            dialog.ask(
                &streamable(&input_stream),
                &mut create_output_interface(),
                &question,
            ),
        );
    }
}

#[test]
fn testDisableStty() {
    let Some(_stty) = stty_or_skip() else { return };

    QuestionHelper::disable_stty();
    let dialog = helper_with_formatter();

    let mut question = choice("Please select a bundle", non_sequential(), Value::Null);
    question.set_max_attempts(Some(1)).expect("attempts");

    // <UP ARROW><UP ARROW><NEWLINE><DOWN ARROW><DOWN ARROW><NEWLINE>
    // Gives `AcmeDemoBundle` with stty
    let input_stream = get_input_stream("\x1b[A\x1b[A\n\x1b[B\x1b[B\n");

    let result = dialog.ask(
        &streamable(&input_stream),
        &mut create_output_interface(),
        &question,
    );
    QuestionHelper::enable_stty();

    let error = result.expect_err("InvalidArgumentException");
    assert!(matches!(error, ConsoleError::InvalidArgument(_)));
    assert!(error.message().contains("invalid"));
}

#[test]
fn testTraversableMultiselectAutocomplete() {
    let Some(_stty) = stty_or_skip() else { return };

    // <NEWLINE>
    // F<TAB><NEWLINE>
    // A<3x UP ARROW><TAB>,F<TAB><NEWLINE>
    // F00<BACKSPACE><BACKSPACE>o<TAB>,A<DOWN ARROW>,<SPACE>SecurityBundle<NEWLINE>
    // Acme<TAB>,<SPACE>As<TAB><29x BACKSPACE>S<TAB><NEWLINE>
    // Ac<TAB>,As<TAB><3x BACKSPACE>d<TAB><NEWLINE>
    let input_stream = get_input_stream(&format!(
        "\nF\t\nA\x1b[A\x1b[A\x1b[A\t,F\t\nF00\x7f\x7fo\t,A\x1b[B\t, SecurityBundle\nAcme\t, As\t{}S\t\nAc\t,As\t\x7f\x7f\x7fd\t\n",
        "\x7f".repeat(29)
    ));

    let dialog = helper_with_formatter();

    let mut question = choice(
        "Please select a bundle (defaults to AcmeDemoBundle and AsseticBundle)",
        list(&[
            "AcmeDemoBundle",
            "AsseticBundle",
            "SecurityBundle",
            "FooBundle",
        ]),
        "0,1",
    );

    // This tests that autocomplete works for all multiselect choices entered by the user
    question.set_multiselect(true);

    for expected in [
        &["AcmeDemoBundle", "AsseticBundle"][..],
        &["FooBundle"],
        &["AsseticBundle", "FooBundle"],
        &["FooBundle", "AsseticBundle", "SecurityBundle"],
        &["SecurityBundle"],
        &["AcmeDemoBundle", "AsseticBundle"],
    ] {
        assert_equals(
            list(expected),
            dialog.ask(
                &streamable(&input_stream),
                &mut create_output_interface(),
                &question,
            ),
        );
    }
}

#[test]
fn testAutocompleteMoveCursorBackwards() {
    let Some(_stty) = stty_or_skip() else { return };

    // F<TAB><BACKSPACE><BACKSPACE><BACKSPACE>
    let input_stream = get_input_stream("F\t\x7f\x7f\x7f");

    let dialog = helper_with_formatter();

    let mut question = Question::new("Question?", "F⭐Y");
    bundles(&mut question, &["F⭐Y"]);

    let mut output = create_output_interface();
    let _ = dialog.ask(&streamable(&input_stream), &mut output, &question);

    assert!(contents(&mut output).ends_with("\x1b[1D\x1b[K\x1b[2D\x1b[K\x1b[1D\x1b[K"));
}

#[test]
fn testQuestionValidatorRepeatsThePrompt() -> Result<()> {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use php2rs_rustfony_console::application::Application;
    use php2rs_rustfony_console::command::command::Code;
    use php2rs_rustfony_console::tester::application_tester::{ApplicationTester, RunOptions};

    let tries = Arc::new(AtomicUsize::new(0));
    let mut application = Application::default();
    application.set_auto_exit(false);
    let command = application.register("question")?.expect("registered");
    let counter = Arc::clone(&tries);
    command.lock().set_code(Code::closure(move |input, output| {
        let mut question = Question::new("This is a promptable question", Value::Null);
        let counter = Arc::clone(&counter);
        question.set_validator(Some(Arc::new(move |value: Value| {
            counter.fetch_add(1, Ordering::SeqCst);
            if !value.is_truthy() {
                return Err(ConsoleError::Other {
                    class: "Exception".to_owned(),
                    message: String::new(),
                });
            }

            Ok(value)
        })));

        QuestionHelper::new().ask(input, output, &question)?;

        Ok(0)
    }));

    let mut tester = ApplicationTester::new(application);
    tester.set_inputs(["", "not-empty"]);

    let status_code = tester.run(
        php2rs_compatibility_tools::value::php_array!["command" => "question"],
        RunOptions {
            interactive: Some(true),
            ..RunOptions::default()
        },
    )?;

    assert_eq!(2, tries.load(Ordering::SeqCst));
    assert_eq!(status_code, 0);
    Ok(())
}

/// `$question->setConstraints([new Url()])`.
fn url_question() -> Question {
    use symfony_validator::console_question::constraint;
    use symfony_validator::constraints::url::{Url, UrlOptions};

    symfony_validator::console_question::register();
    let mut question = Question::new("Enter a URL", Value::Null);
    question.set_constraints(vec![constraint(Arc::new(Url::new(UrlOptions::default())))]);
    question
}

#[test]
fn testAskWithConstraintsWithoutDispatcherValidValue() {
    let dialog = QuestionHelper::new();

    let question = url_question();

    let input_stream = get_input_stream("https://symfony.com\n");

    assert_eq!(
        Value::from("https://symfony.com"),
        dialog
            .ask(
                &streamable(&input_stream),
                &mut create_output_interface(),
                &question
            )
            .expect("answer")
    );
}

#[test]
fn testAskWithConstraintsWithoutDispatcherInvalidThenValid() {
    let dialog = QuestionHelper::new();

    let question = url_question();

    let input_stream = get_input_stream("not-a-url\nhttps://symfony.com\n");

    let mut output = create_output_interface();
    assert_eq!(
        Value::from("https://symfony.com"),
        dialog
            .ask(&streamable(&input_stream), &mut output, &question)
            .expect("answer")
    );

    let output_content = contents(&mut output);
    assert!(
        output_content.contains("This value is not a valid URL."),
        "{output_content}"
    );
}

#[test]
fn testAskWithConstraintsWithoutDispatcherExceedsMaxAttempts() {
    let dialog = QuestionHelper::new();

    let mut question = url_question();
    question.set_max_attempts(Some(1)).expect("setMaxAttempts");

    let input_stream = get_input_stream("not-a-url\n");

    let error = dialog
        .ask(
            &streamable(&input_stream),
            &mut create_output_interface(),
            &question,
        )
        .expect_err("Exception");
    assert_eq!("This value is not a valid URL.", error.message());
}

#[test]
fn testAskWithConstraintsWithDispatcher() {
    use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
    use symfony_validator::console_question::ValidateQuestionInputListener;

    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_subscriber(Arc::new(ValidateQuestionInputListener::new(
            symfony_validator::validation::create_validator(),
        )))
        .expect("addSubscriber");

    let dialog = QuestionHelper::with_dispatcher(Arc::new(dispatcher));

    let mut question = Question::new("Enter a URL", Value::Null);
    question.set_constraints(vec![symfony_validator::console_question::constraint(
        Arc::new(symfony_validator::constraints::url::Url::new(
            symfony_validator::constraints::url::UrlOptions::default(),
        )),
    )]);

    let input_stream = get_input_stream("not-a-url\nhttps://symfony.com\n");

    let mut output = create_output_interface();
    assert_eq!(
        Value::from("https://symfony.com"),
        dialog
            .ask(&streamable(&input_stream), &mut output, &question)
            .expect("answer")
    );

    let output_content = contents(&mut output);
    assert!(
        output_content.contains("This value is not a valid URL."),
        "{output_content}"
    );
}

#[test]
fn testChoiceKeysWithATrailingBackslash() {
    let mut choices = PhpArray::new();
    choices.insert("C:\\", Value::from("first"));
    choices.insert("D:\\", Value::from("second"));
    let question = choice("Which drive?", choices, Value::Null);
    let mut output = create_output_interface();
    QuestionHelper::new()
        .ask(
            &streamable(&get_input_stream("C:\\\n")),
            &mut output,
            &question,
        )
        .expect("ask");

    let written = contents(&mut output);
    let expected = "Which drive?\n  [C:\\] first\n  [D:\\] second\n > ";
    assert!(written.starts_with(expected), "{written:?}");
}

#[test]
fn testErrorWithATrailingBackslash() {
    let validator: Callback = Arc::new(|value: Value| {
        if value != Value::from("/") {
            return Err(ConsoleError::InvalidArgument(
                "The path must not end with \\".to_owned(),
            ));
        }

        Ok(value)
    });
    let mut question = Question::new("Which path?", Value::Null);
    question.set_validator(Some(validator));
    let mut output = create_output_interface();
    QuestionHelper::new()
        .ask(
            &streamable(&get_input_stream("a\\\n/\n")),
            &mut output,
            &question,
        )
        .expect("ask");

    assert_eq!(
        "Which path?The path must not end with \\\nWhich path?",
        contents(&mut output)
    );
}

#[rstest]
#[case::completed("Smith, Ja\n", "Smith, Jane", who())]
#[case::completed_with_a_tab("Smith, Ja\t\n", "Smith, Jane", who())]
#[case::fully_typed("Smith, Jane\n", "Smith, Jane", who())]
#[case::choice(
    "Yes, overwrite\n",
    "Yes, overwrite",
    choice("Continue?", list(&["Yes, overwrite", "No, keep it"]), Value::Null)
)]
fn testAutocompleteValuesWithCommas(
    #[case] answer: &str,
    #[case] expected: &str,
    #[case] mut question: Question,
) {
    let Some(_stty) = stty_or_skip() else { return };

    question.set_max_attempts(Some(1)).expect("attempts");
    assert_same(
        expected,
        helper_with_formatter().ask(
            &streamable(&get_input_stream(answer)),
            &mut create_output_interface(),
            &question,
        ),
    );
}

fn who() -> Question {
    let mut question = Question::new("Who?", Value::Null);
    bundles(&mut question, &["Smith, John", "Smith, Jane"]);
    question
}

const TRUNCATED: &str = "The value was possibly truncated by your shell or terminal emulator";

fn secret_question() -> Question {
    let mut question = Question::new("Secret: ", Value::Null);
    question.set_hidden(true).expect("hidden");
    question
}

/// The answer of 4,094 characters and the input that gives it.
fn long_secret() -> (String, Input) {
    let secret = "a".repeat(4094);
    let input = streamable(&get_input_stream(&format!("{secret}\n")));
    (secret, input)
}

#[test]
fn testAskHiddenResponseTruncationWarning() {
    // ConsoleOutputInterface writes the warning to error output without requiring warning()
    let (secret, input) = long_secret();
    let mut console_output = TestOutput::new(false, VERBOSITY_NORMAL, None);
    let mut dialog = QuestionHelper::new();
    assert_same(
        secret.as_str(),
        dialog.ask(&input, &mut console_output, &secret_question()),
    );
    let warning = console_output.get_error_output_contents();
    assert!(warning.contains(TRUNCATED), "{warning}");
    assert!(!console_output.get_output_contents().contains(TRUNCATED));

    // Plain OutputInterface with FormatterHelper formats the warning block
    let (secret, input) = long_secret();
    let mut buffered_output = create_output_interface();
    dialog = helper_with_formatter();
    assert_same(
        secret.as_str(),
        dialog.ask(&input, &mut buffered_output, &secret_question()),
    );
    let warning = contents(&mut buffered_output);
    assert!(warning.contains(TRUNCATED), "{warning}");

    // StyleInterface keeps calling warning()
    let (secret, input) = long_secret();
    let mut style_buffer = create_output_interface();
    let mut style = SymfonyStyle::new(&input, &mut style_buffer).expect("style");
    assert_same(
        secret.as_str(),
        dialog.ask(&input, &mut style, &secret_question()),
    );
    let warning = contents(&mut style_buffer);
    assert!(warning.contains("[WARNING]"), "{warning}");
    assert!(warning.contains(TRUNCATED), "{warning}");
}

#[test]
fn testAskThrowsExceptionOnMissingInputForHiddenQuestion() {
    let mut question = Question::new("Password?", Value::Null);
    question.set_hidden(true).expect("hidden");

    let error = QuestionHelper::new()
        .ask(
            &streamable(&get_input_stream("")),
            &mut create_output_interface(),
            &question,
        )
        .expect_err("MissingInputException");
    assert_eq!(ConsoleError::MissingInput("Aborted.".to_owned()), error);
}

#[test]
fn testAskThrowsExceptionAfterLastAnswerWithoutLineBreak() {
    let dialog = QuestionHelper::new();
    let input = streamable(&get_input_stream("foo\nbar"));
    let ask = |question: &str| {
        dialog.ask(
            &input,
            &mut create_output_interface(),
            &Question::new(question, Value::Null),
        )
    };

    assert_same("foo", ask("First?"));
    assert_same("bar", ask("Last?"));

    assert_eq!(
        ConsoleError::MissingInput("Aborted.".to_owned()),
        ask("Missing?").expect_err("MissingInputException")
    );
}

#[test]
fn testValidatorExceptionPropagatesOnLastAnswerWithoutLineBreak() {
    let mut question = Question::new("What's your name?", Value::Null);
    question.set_max_attempts(Some(3)).expect("attempts");
    question.set_validator(Some(Arc::new(|value: Value| {
        let value = value.to_php_string().unwrap_or_default();
        Err(ConsoleError::Other {
            class: "InvalidArgumentException".to_owned(),
            message: format!("Invalid value: \"{}\".", value.to_string_lossy()),
        })
    })));

    let error = QuestionHelper::new()
        .ask(
            &streamable(&get_input_stream("foo")),
            &mut create_output_interface(),
            &question,
        )
        .expect_err("InvalidArgumentException");
    assert!(is_invalid_argument(&error));
    assert_eq!("Invalid value: \"foo\".", error.message());
}

#[test]
fn testAskChoiceWithConstraintsValidatesTheSelectedChoice() {
    use symfony_validator::console_question::{constraint, register};
    use symfony_validator::constraints::abstract_comparison::ComparisonOptions;
    use symfony_validator::constraints::comparisons::EqualTo;

    register();
    let mut question = choice("Who is your favorite superhero?", heroes(), Value::Null);
    question.set_constraints(vec![constraint(Arc::new(
        EqualTo::new(ComparisonOptions {
            value: "Batman".into(),
            ..ComparisonOptions::default()
        })
        .expect("EqualTo"),
    ))]);

    let mut output = create_output_interface();
    assert_same(
        "Batman",
        QuestionHelper::new().ask(
            &streamable(&get_input_stream("0\n1\n")),
            &mut output,
            &question,
        ),
    );

    let output = contents(&mut output);
    assert!(
        output.contains("This value should be equal to \"Batman\"."),
        "{output}"
    );
}

#[test]
fn testAskMultiselectChoiceWithConstraintsValidatesTheSelectedChoices() {
    use symfony_validator::console_question::{constraint, register};
    use symfony_validator::constraints::count::{Count, CountOptions};

    register();
    let mut question = choice("Who are your favorite superheros?", heroes(), Value::Null);
    question.set_multiselect(true);
    let count = Count::new(CountOptions {
        min: Some(2),
        min_message: Some("Select at least two superheros.".to_owned()),
        ..CountOptions::default()
    })
    .expect("Count");
    question.set_constraints(vec![constraint(Arc::new(count))]);

    let mut output = create_output_interface();
    assert_same(
        list(&["Superman", "Batman"]),
        QuestionHelper::new().ask(
            &streamable(&get_input_stream("2\n0,1\n")),
            &mut output,
            &question,
        ),
    );

    let output = contents(&mut output);
    assert!(
        output.contains("Select at least two superheros."),
        "{output}"
    );
}
