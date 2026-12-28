//! Upstream: symfony/microsoft-teams-notifier Tests/Action/Input/DateInputTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_microsoft_teams_notifier::action::input::{DateInput, InputInterface};
use php2rs_rustfony_microsoft_teams_notifier::test::action::input::abstract_input_test_case::{
    self as test_case, AbstractInputTestCase,
};

use crate::{assert_same, entry, json};

struct DateInputTest;

impl AbstractInputTestCase for DateInputTest {
    type Input = DateInput;

    fn create_input(&self) -> DateInput {
        DateInput::new()
    }
}

#[test]
fn testId() {
    test_case::test_id(&DateInputTest);
}

#[test]
fn testIsRequiredWithFalse() {
    test_case::test_is_required_with_false(&DateInputTest);
}

#[test]
fn testIsRequiredWithTrue() {
    test_case::test_is_required_with_true(&DateInputTest);
}

#[test]
fn testTitle() {
    test_case::test_title(&DateInputTest);
}

#[test]
fn testValue() {
    test_case::test_value(&DateInputTest);
}

#[test]
fn testIncludeTimeWithTrue() {
    let input = DateInputTest.create_input().include_time(true);

    assert_same(&Value::Bool(true), &entry(&input.to_array(), "includeTime"));
}

#[test]
fn testIncludeTimeWithFalse() {
    let input = DateInputTest.create_input().include_time(false);

    assert_same(
        &Value::Bool(false),
        &entry(&input.to_array(), "includeTime"),
    );
}

#[test]
fn testToArray() {
    assert_same(
        &json(r#"{"@type":"DateInput"}"#),
        &Value::Array(DateInputTest.create_input().to_array()),
    );
}
