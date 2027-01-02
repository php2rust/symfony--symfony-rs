//! `QuestionTest`, `ChoiceQuestionTest` and `ConfirmationQuestionTest`,
//! with upstream's names and assertions. A data provider's rows are the
//! cases of one test, each checked in turn.
//!
//! Upstream: symfony/console Tests/Question/QuestionTest.php Tests/Question/ChoiceQuestionTest.php Tests/Question/ConfirmationQuestionTest.php

#![expect(clippy::expect_used, reason = "a failed setup step is a test failure")]

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_console::exception::ConsoleError;
use php2rs_rustfony_console::question::question::{AutocompleterCallback, Callback, Question};
use rstest::rstest;

fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|v| Value::from(*v)))
}

fn question() -> Question {
    Question::new("Test question", Value::Null)
}

fn empty_autocompleter() -> AutocompleterCallback {
    Arc::new(|_: &[u8]| Ok(PhpArray::new()))
}

#[test]
fn testGetQuestion() {
    assert_eq!("Test question", question().get_question());
}

#[test]
fn testGetDefault() {
    let question = Question::new("Test question", "Default value");
    assert!(
        question
            .get_default()
            .identical(&Value::from("Default value"))
    );
}

#[test]
fn testGetDefaultDefault() {
    assert!(question().get_default().is_null());
}

#[test]
fn testIsSetHidden() {
    for hidden in [true, false] {
        let mut question = question();
        question.set_hidden(hidden).expect("setHidden");
        assert_eq!(hidden, question.is_hidden());
    }
}

#[test]
fn testIsHiddenDefault() {
    assert!(!question().is_hidden());
}

#[test]
fn testSetHiddenWithAutocompleterCallback() {
    let mut question = question();
    question
        .set_autocompleter_callback(Some(empty_autocompleter()))
        .expect("callback");

    let error = question.set_hidden(true).expect_err("LogicException");
    assert_eq!(
        ConsoleError::Logic("A hidden question cannot use the autocompleter.".to_owned()),
        error
    );
}

#[test]
fn testSetHiddenWithNoAutocompleterCallback() {
    let mut question = question();
    question
        .set_autocompleter_callback(Some(empty_autocompleter()))
        .expect("callback");
    question.set_autocompleter_callback(None).expect("null");

    assert!(question.set_hidden(true).is_ok());
}

#[test]
fn testIsSetHiddenFallback() {
    for hidden in [true, false] {
        let mut question = question();
        question.set_hidden_fallback(hidden);
        assert_eq!(hidden, question.is_hidden_fallback());
    }
}

#[test]
fn testIsHiddenFallbackDefault() {
    assert!(question().is_hidden_fallback());
}

#[test]
fn testGetSetAutocompleterValues() {
    let mut associative = PhpArray::new();
    associative.insert("a", Value::from("c"));
    associative.insert("b", Value::from("d"));
    let keyed = |pairs: Vec<(Key, &str)>| {
        let array: PhpArray = pairs
            .into_iter()
            .map(|(key, value)| (key, Value::from(value)))
            .collect();
        Value::Array(array)
    };
    let mut keys_and_values = PhpArray::list([Value::Int(2)]);
    for value in ["name", "a", "b"] {
        keys_and_values.push(Value::from(value)).expect("push");
    }
    let cases = [
        ("empty array", Value::Array(list(&[])), Some(list(&[]))),
        (
            "sparse integer keys",
            keyed(vec![(Key::Int(2), "a"), (Key::Int(5), "b")]),
            Some(list(&["a", "b"])),
        ),
        (
            "integer string key",
            keyed(vec![(Key::from("42"), "a")]),
            Some(list(&["a"])),
        ),
        (
            "mixed keys with string last",
            keyed(vec![(Key::Int(2), "a"), (Key::from("name"), "b")]),
            Some(keys_and_values),
        ),
        (
            "string key with leading zero",
            keyed(vec![(Key::from("01"), "a")]),
            Some(list(&["01", "a"])),
        ),
        (
            "array",
            Value::Array(list(&["a", "b", "c", "d"])),
            Some(list(&["a", "b", "c", "d"])),
        ),
        (
            "associative array",
            Value::Array(associative),
            Some(list(&["a", "b", "c", "d"])),
        ),
        (
            "iterator",
            Value::new_object(ArrayIterator::new(list(&["a", "b", "c", "d"]))),
            Some(list(&["a", "b", "c", "d"])),
        ),
        ("null", Value::Null, None),
    ];
    for (name, values, expect_values) in cases {
        let mut question = question();
        question.set_autocompleter_values(&values).expect(name);
        assert_eq!(
            expect_values,
            question.get_autocompleter_values().expect(name),
            "{name}"
        );
    }
}

/// `stdClass`.
#[derive(Debug)]
struct StdClass;

impl PhpObject for StdClass {
    fn class(&self) -> &'static str {
        "stdClass"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

#[test]
fn testSetAutocompleterValuesInvalid() {
    for values in [
        Value::from("Potato"),
        Value::new_object(StdClass),
        Value::Bool(false),
    ] {
        let error = question()
            .set_autocompleter_values(&values)
            .map(|_| ())
            .expect_err("TypeError");
        assert_eq!("TypeError", error.class());
    }
}

/// A mock `\IteratorAggregate` that counts its `getIterator()` calls.
#[derive(Debug)]
struct CountingAggregate {
    values: PhpArray,
    calls: Mutex<usize>,
}

impl PhpObject for CountingAggregate {
    fn class(&self) -> &'static str {
        "IteratorAggregate"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(class, "IteratorAggregate" | "Traversable")
    }

    fn traverse(
        &self,
    ) -> Option<Result<Vec<(Value, Value)>, php2rs_compatibility_tools::value::Thrown>> {
        if let Ok(mut calls) = self.calls.lock() {
            *calls += 1;
        }
        Some(Ok(self
            .values
            .iter()
            .map(|(k, v)| {
                let key = match k {
                    php2rs_compatibility_tools::value::Key::Int(i) => Value::Int(*i),
                    php2rs_compatibility_tools::value::Key::Str(s) => Value::String(s.clone()),
                };
                (key, v.clone())
            })
            .collect()))
    }
}

#[test]
fn testSetAutocompleterValuesWithTraversable() {
    let mut question1 = Question::new("Test question 1", Value::Null);
    let iterator1 = Arc::new(CountingAggregate {
        values: list(&["Potato"]),
        calls: Mutex::new(0),
    });
    question1
        .set_autocompleter_values(&Value::Object(iterator1.clone()))
        .expect("values");

    let mut question2 = Question::new("Test question 2", Value::Null);
    let iterator2 = Arc::new(CountingAggregate {
        values: list(&["Carrot"]),
        calls: Mutex::new(0),
    });
    question2
        .set_autocompleter_values(&Value::Object(iterator2.clone()))
        .expect("values");

    // Call multiple times to verify that Traversable result is cached, and
    // that there is no crosstalk between cached copies.
    assert_eq!(
        Some(list(&["Potato"])),
        question1.get_autocompleter_values().expect("1")
    );
    assert_eq!(
        Some(list(&["Carrot"])),
        question2.get_autocompleter_values().expect("2")
    );
    assert_eq!(
        Some(list(&["Potato"])),
        question1.get_autocompleter_values().expect("1")
    );
    assert_eq!(
        Some(list(&["Carrot"])),
        question2.get_autocompleter_values().expect("2")
    );

    // ->expects($this->once())->method('getIterator')
    assert_eq!(1, *iterator1.calls.lock().expect("calls"));
    assert_eq!(1, *iterator2.calls.lock().expect("calls"));
}

#[test]
fn testGetAutocompleterValuesDefault() {
    assert_eq!(None, question().get_autocompleter_values().expect("values"));
}

#[test]
fn testGetSetAutocompleterCallback() {
    let callback = empty_autocompleter();
    let mut question = question();
    question
        .set_autocompleter_callback(Some(callback.clone()))
        .expect("callback");
    assert!(
        question
            .get_autocompleter_callback()
            .is_some_and(|c| Arc::ptr_eq(c, &callback))
    );
}

#[test]
fn testGetAutocompleterCallbackDefault() {
    assert!(question().get_autocompleter_callback().is_none());
}

#[test]
fn testSetAutocompleterCallbackWhenHidden() {
    let mut question = question();
    question.set_hidden(true).expect("hidden");

    let error = question
        .set_autocompleter_callback(Some(empty_autocompleter()))
        .map(|_| ())
        .expect_err("LogicException");
    assert_eq!(
        ConsoleError::Logic("A hidden question cannot use the autocompleter.".to_owned()),
        error
    );
}

#[test]
fn testSetAutocompleterCallbackWhenNotHidden() {
    let mut question = question();
    question.set_hidden(true).expect("hidden");
    question.set_hidden(false).expect("not hidden");

    assert!(
        question
            .set_autocompleter_callback(Some(empty_autocompleter()))
            .is_ok()
    );
}

#[test]
fn testGetSetValidator() {
    let identity: Callback = Arc::new(Ok);
    for callback in [Some(identity), None] {
        let mut question = question();
        question.set_validator(callback.clone());
        match (callback, question.get_validator()) {
            (
                Some(expected),
                Some(php2rs_rustfony_console::question::question::Validator::Callback(actual)),
            ) => {
                assert!(Arc::ptr_eq(&expected, actual));
            }
            (None, None) => {}
            (expected, actual) => panic!("{:?} != {actual:?}", expected.is_some()),
        }
    }
}

#[test]
fn testGetValidatorDefault() {
    assert!(question().get_validator().is_none());
}

#[test]
fn testGetSetMaxAttempts() {
    for attempts in [Some(1), Some(5), None] {
        let mut question = question();
        question.set_max_attempts(attempts).expect("attempts");
        assert_eq!(attempts, question.get_max_attempts());
    }
}

#[test]
fn testSetMaxAttemptsInvalid() {
    for attempts in [0, -1] {
        let error = question()
            .set_max_attempts(Some(attempts))
            .map(|_| ())
            .expect_err("InvalidArgumentException");
        assert!(error.is_invalid_argument());
        assert_eq!(
            "Maximum number of attempts must be a positive value.",
            error.message()
        );
    }
}

#[test]
fn testGetMaxAttemptsDefault() {
    assert_eq!(None, question().get_max_attempts());
}

#[test]
fn testGetSetNormalizer() {
    let normalizer: Callback = Arc::new(Ok);
    let mut question = question();
    question.set_normalizer(normalizer.clone());
    assert!(
        question
            .get_normalizer()
            .is_some_and(|n| Arc::ptr_eq(n, &normalizer))
    );
}

#[test]
fn testGetNormalizerDefault() {
    assert!(question().get_normalizer().is_none());
}

#[test]
fn testSetMultiline() {
    for multiline in [true, false] {
        let mut question = question();
        let ret: *const Question = question.set_multiline(multiline);
        assert!(std::ptr::eq(ret, &raw const question));
        assert_eq!(multiline, question.is_multiline());
    }
}

#[test]
fn testIsMultilineDefault() {
    assert!(!question().is_multiline());
}

// ChoiceQuestionTest

fn assert_equals(expected: &Value, actual: &Value, message: &str) {
    assert!(
        php2rs_compatibility_tools::value::compare::loose_equals(expected, actual),
        "{message}: {actual:?} != {expected:?}"
    );
}

#[test]
fn testSelectUseCases() {
    let choices = || {
        let mut choices = list(&[
            "First response",
            "Second response",
            "Third response",
            "Fourth response",
        ]);
        choices.push(Value::Null).expect("push");
        choices
    };
    let strings = |s: &[&str]| s.iter().map(|v| Value::from(*v)).collect::<Vec<_>>();
    let cases: Vec<(bool, Vec<Value>, Value, &str, Value)> = vec![
        (
            false,
            strings(&[
                "First response",
                "First response ",
                " First response",
                " First response ",
            ]),
            Value::from("First response"),
            "When passed single answer on singleSelect, the defaultValidator must return this answer as a string",
            Value::Null,
        ),
        (
            true,
            strings(&[
                "First response",
                "First response ",
                " First response",
                " First response ",
            ]),
            Value::Array(list(&["First response"])),
            "When passed single answer on MultiSelect, the defaultValidator must return this answer as an array",
            Value::Null,
        ),
        (
            true,
            strings(&[
                "First response,Second response",
                " First response , Second response ",
            ]),
            Value::Array(list(&["First response", "Second response"])),
            "When passed multiple answers on MultiSelect, the defaultValidator must return these answers as an array",
            Value::Null,
        ),
        (
            false,
            vec![Value::Null],
            Value::Null,
            "When used null as default single answer on singleSelect, the defaultValidator must return this answer as null",
            Value::Null,
        ),
        (
            false,
            strings(&["First response"]),
            Value::from("First response"),
            "When used a string as default single answer on singleSelect, the defaultValidator must return this answer as a string",
            Value::from("First response"),
        ),
        (
            false,
            vec![Value::Int(0)],
            Value::from("First response"),
            "When passed single answer using choice's key, the defaultValidator must return the choice value",
            Value::Null,
        ),
        (
            true,
            strings(&["0, 2"]),
            Value::Array(list(&["First response", "Third response"])),
            "When passed multiple answers using choices' key, the defaultValidator must return the choice values in an array",
            Value::Null,
        ),
    ];
    for (multi_select, answers, expected, message, default) in cases {
        let mut question = Question::choice("A question", choices(), default).expect("choices");
        question.set_multiselect(multi_select);

        for answer in answers {
            let actual = question
                .validate(answer)
                .expect("validator")
                .expect(message);

            assert_equals(&actual, &expected, message);
        }
    }
}

#[test]
fn testNonTrimmable() {
    let mut question = Question::choice(
        "A question",
        list(&["First response ", " Second response", "  Third response  "]),
        Value::Null,
    )
    .expect("choices");
    question.set_trimmable(false);

    assert!(
        Value::from("  Third response  ").identical(
            &question
                .validate(Value::from("  Third response  "))
                .expect("validator")
                .expect("valid")
        )
    );

    question.set_multiselect(true);

    assert!(
        Value::Array(list(&["First response ", " Second response"])).identical(
            &question
                .validate(Value::from("First response , Second response"))
                .expect("validator")
                .expect("valid")
        )
    );
}

/// `StringChoice`: a `\Stringable` object.
#[derive(Debug)]
struct StringChoice(String);

impl PhpObject for StringChoice {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\Question\\StringChoice"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.0.as_str()))
    }
}

#[test]
fn testSelectAssociativeChoices() {
    let mut choices = PhpArray::new();
    choices.insert("0", Value::from("First choice"));
    choices.insert("foo", Value::from("Foo"));
    choices.insert("99", Value::from("N°99"));
    choices.insert(
        "string object",
        Value::new_object(StringChoice("String Object".to_owned())),
    );
    let question = Question::choice("A question", choices, Value::Null).expect("choices");

    let cases = [
        ("select \"0\" choice by key", "0", "0"),
        ("select \"0\" choice by value", "First choice", "0"),
        ("select by key", "foo", "foo"),
        ("select by value", "Foo", "foo"),
        ("select by key, with numeric key", "99", "99"),
        ("select by value, with numeric key", "N°99", "99"),
        (
            "select by key, with string object value",
            "string object",
            "string object",
        ),
        (
            "select by value, with string object value",
            "String Object",
            "string object",
        ),
    ];
    for (name, provided_answer, expected_value) in cases {
        let actual = question
            .validate(Value::from(provided_answer))
            .expect("validator")
            .expect(name);
        assert!(
            Value::from(expected_value).identical(&actual),
            "{name}: {actual:?}"
        );
    }
}

#[test]
fn testSelectWithNonStringChoices() {
    let result1 = Value::new_object(StringChoice("foo".to_owned()));
    let result2 = Value::new_object(StringChoice("bar".to_owned()));
    let result3 = Value::new_object(StringChoice("baz".to_owned()));
    let mut question = Question::choice(
        "A question",
        PhpArray::list(vec![result1.clone(), result2.clone(), result3.clone()]),
        Value::Null,
    )
    .expect("choices");

    let validate = |question: &Question, answer: Value| {
        question
            .validate(answer)
            .expect("validator")
            .expect("valid")
    };
    assert!(
        result1.identical(&validate(&question, Value::from("foo"))),
        "answer can be selected by its string value"
    );
    assert!(
        result1.identical(&validate(&question, Value::Int(0))),
        "answer can be selected by index"
    );

    question.set_multiselect(true);

    assert!(
        Value::Array(PhpArray::list(vec![result3, result2]))
            .identical(&validate(&question, Value::from("baz, bar")))
    );
}

// ConfirmationQuestionTest

#[test]
fn testDefaultRegexUsecases() {
    let cases: [(bool, &[&str], bool, &str); 4] = [
        (
            true,
            &["y", "Y", "yes", "YES", "yEs", ""],
            true,
            "When default is true, the normalizer must return true for \"%s\"",
        ),
        (
            true,
            &["n", "N", "no", "NO", "nO", "foo", "1", "0"],
            false,
            "When default is true, the normalizer must return false for \"%s\"",
        ),
        (
            false,
            &["y", "Y", "yes", "YES", "yEs"],
            true,
            "When default is false, the normalizer must return true for \"%s\"",
        ),
        (
            false,
            &["n", "N", "no", "NO", "nO", "foo", "1", "0", ""],
            false,
            "When default is false, the normalizer must return false for \"%s\"",
        ),
    ];
    for (default, answers, expected, message) in cases {
        let sut = Question::confirmation("A question", default, None);

        for answer in answers {
            let normalizer = sut.get_normalizer().expect("normalizer");
            let actual = normalizer(Value::from(*answer)).expect("normalized");
            assert_equals(
                &Value::Bool(expected),
                &actual,
                &message.replace("%s", answer),
            );
        }
    }
}

fn enabled_or_false() -> Question {
    let choices = PhpArray::list([Value::from("enabled"), Value::Bool(false)]);
    Question::choice("A question", choices, Value::Null).expect("choices")
}

fn validated(question: &Question, answer: Value) -> Result<Value, ConsoleError> {
    question.validate(answer).expect("validator")
}

#[test]
fn testSelectFalseChoice() -> Result<(), ConsoleError> {
    let mut question = enabled_or_false();

    assert_eq!(Value::Bool(false), validated(&question, "1".into())?);

    question.set_trimmable(false);
    assert_eq!(
        Value::Bool(false),
        validated(&question, Value::Bool(false))?
    );
    Ok(())
}

#[test]
fn testMultiselectWithFalseChoice() -> Result<(), ConsoleError> {
    let mut question = enabled_or_false();
    question.set_multiselect(true);

    assert_eq!(
        Value::Array(PhpArray::list([Value::from("enabled"), Value::Bool(false)])),
        validated(&question, "enabled,1".into())?
    );
    assert_eq!(
        Value::Array(PhpArray::list([Value::Bool(false)])),
        validated(&question, "1".into())?
    );
    Ok(())
}

#[test]
fn testSelectAssociativeFalseChoice() -> Result<(), ConsoleError> {
    let mut choices = PhpArray::new();
    choices.insert("enabled", Value::from("yes"));
    choices.insert("disabled", Value::Bool(false));
    let question = Question::choice("A question", choices, Value::Null)?;

    assert_eq!(
        Value::from("disabled"),
        validated(&question, "disabled".into())?
    );
    Ok(())
}

#[test]
fn testInvalidChoiceWithFalseValue() {
    let error =
        validated(&enabled_or_false(), "invalid".into()).expect_err("an InvalidArgumentException");
    assert!(error.is_invalid_argument());
}

fn strings(values: &[&str]) -> Vec<(Key, Value)> {
    values
        .iter()
        .zip(0..)
        .map(|(value, key)| (Key::Int(key), Value::from(*value)))
        .collect()
}

fn values<const N: usize>(values: [Value; N]) -> Vec<(Key, Value)> {
    values
        .into_iter()
        .zip(0..)
        .map(|(value, key)| (Key::Int(key), value))
        .collect()
}

fn keyed<const N: usize>(values: [(&str, Value); N]) -> Vec<(Key, Value)> {
    values.map(|(key, value)| (Key::from(key), value)).to_vec()
}

#[rstest]
#[case::a_longer_number_after_an_equal_shorter_one(strings(&["8.1", "8.10", "8.2"]), "8.10", "8.10".into(), false)]
#[case::a_trailing_zero(strings(&["3.2", "3.20"]), "3.20", "3.20".into(), false)]
#[case::an_integer_after_an_equal_float(strings(&["1.0", "1"]), "1", "1".into(), false)]
#[case::associative_choices(keyed([("a", "8.1".into()), ("b", "8.10".into())]), "8.10", "b".into(), false)]
#[case::multiselect(strings(&["8.1", "8.10", "8.2"]), "8.10,8.1", Value::Array(list(&["8.10", "8.1"])), true)]
#[case::an_integer_by_its_text(values([10.into(), 20.into()]), "20", 20.into(), false)]
#[case::a_float_by_its_text(values([1.5.into(), 2.5.into()]), "2.5", 2.5.into(), false)]
#[case::a_key_before_a_false_choice(values(["enabled".into(), false.into()]), "0", "enabled".into(), false)]
#[case::a_true_choice_by_its_text(values(["abc".into(), true.into()]), "1", true.into(), false)]
#[case::a_key_before_a_text_with_spaces(
    keyed([("dev", "Development".into()), ("prod", " dev ".into())]),
    "dev",
    "dev".into(),
    false
)]
fn testSelectByDisplayedText(
    #[case] choices: Vec<(Key, Value)>,
    #[case] answer: &str,
    #[case] expected: Value,
    #[case] multiselect: bool,
) {
    let choices = choices.into_iter().collect();
    let mut question = Question::choice("A question", choices, Value::Null).expect("choices");
    question.set_multiselect(multiselect);

    let selected = validated(&question, Value::from(answer)).expect("a choice");
    assert!(
        expected.identical(&selected),
        "{selected:?} !== {expected:?}"
    );
}

#[rstest]
#[case::any_text_for_a_true_choice(values(["abc".into(), true.into()]), "xyz")]
#[case::any_text_for_an_associative_true_choice(keyed([("yes", true.into()), ("no", false.into())]), "nonsense")]
#[case::another_spelling_of_a_number(strings(&["8.1", "8.2"]), "8.10")]
#[case::scientific_notation(strings(&["-1", "10"]), "1e1")]
#[case::a_leading_zero(values([1.into(), 2.into()]), "01")]
#[case::choices_without_a_text(
    values([Value::Array(list(&["x"])), Value::new_object(StdClass)]),
    "x"
)]
fn testAnswerMatchingNoChoice(#[case] choices: Vec<(Key, Value)>, #[case] answer: &str) {
    let choices = choices.into_iter().collect();
    let question = Question::choice("A question", choices, Value::Null).expect("choices");

    let error = validated(&question, Value::from(answer)).expect_err("InvalidArgumentException");
    assert!(error.is_invalid_argument(), "{error:?}");
}
