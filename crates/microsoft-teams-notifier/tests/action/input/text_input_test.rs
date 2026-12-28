//! Upstream: symfony/microsoft-teams-notifier Tests/Action/Input/TextInputTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_microsoft_teams_notifier::action::input::{InputInterface, TextInput};
use php2rs_rustfony_microsoft_teams_notifier::test::action::input::abstract_input_test_case::{
    self as test_case, AbstractInputTestCase,
};

use crate::{assert_same, entry, json};

struct TextInputTest;

impl AbstractInputTestCase for TextInputTest {
    type Input = TextInput;

    fn create_input(&self) -> TextInput {
        TextInput::new()
    }
}

#[test]
fn testId() {
    test_case::test_id(&TextInputTest);
}

#[test]
fn testIsRequiredWithFalse() {
    test_case::test_is_required_with_false(&TextInputTest);
}

#[test]
fn testIsRequiredWithTrue() {
    test_case::test_is_required_with_true(&TextInputTest);
}

#[test]
fn testTitle() {
    test_case::test_title(&TextInputTest);
}

#[test]
fn testValue() {
    test_case::test_value(&TextInputTest);
}

#[test]
fn testIsMultilineWithTrue() {
    let input = TextInputTest.create_input().is_multiline(true);

    assert_same(&Value::Bool(true), &entry(&input.to_array(), "isMultiline"));
}

#[test]
fn testIsMultilineWithFalse() {
    let input = TextInputTest.create_input().is_multiline(false);

    assert_same(
        &Value::Bool(false),
        &entry(&input.to_array(), "isMultiline"),
    );
}

#[test]
fn testMaxLength() {
    let value = 10;
    let input = TextInputTest.create_input().max_length(value);

    assert_same(&Value::Int(value), &entry(&input.to_array(), "maxLength"));
}

#[test]
fn testToArray() {
    assert_same(
        &json(r#"{"@type":"TextInput"}"#),
        &Value::Array(TextInputTest.create_input().to_array()),
    );
}
