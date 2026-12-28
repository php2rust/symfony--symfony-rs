//! Upstream: symfony/microsoft-teams-notifier Tests/Action/Input/MultiChoiceInputTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_microsoft_teams_notifier::action::input::{InputInterface, MultiChoiceInput};
use php2rs_rustfony_microsoft_teams_notifier::test::action::input::abstract_input_test_case::{
    self as test_case, AbstractInputTestCase,
};
use rstest::rstest;

use crate::{assert_same, entry, json};

struct MultiChoiceInputTest;

impl AbstractInputTestCase for MultiChoiceInputTest {
    type Input = MultiChoiceInput;

    fn create_input(&self) -> MultiChoiceInput {
        MultiChoiceInput::new()
    }
}

#[test]
fn testId() {
    test_case::test_id(&MultiChoiceInputTest);
}

#[test]
fn testIsRequiredWithFalse() {
    test_case::test_is_required_with_false(&MultiChoiceInputTest);
}

#[test]
fn testIsRequiredWithTrue() {
    test_case::test_is_required_with_true(&MultiChoiceInputTest);
}

#[test]
fn testTitle() {
    test_case::test_title(&MultiChoiceInputTest);
}

#[test]
fn testValue() {
    test_case::test_value(&MultiChoiceInputTest);
}

#[test]
fn testTarget() {
    let input = MultiChoiceInputTest
        .create_input()
        .choice("DISPLAY", "VALUE");

    assert_same(
        &json(r#"[{"display":"DISPLAY","value":"VALUE"}]"#),
        &entry(&input.to_array(), "choices"),
    );
}

#[test]
fn testIsMultiSelectWithTrue() {
    let input = MultiChoiceInputTest.create_input().is_multi_select(true);

    assert_same(
        &Value::Bool(true),
        &entry(&input.to_array(), "isMultiSelect"),
    );
}

#[test]
fn testIsMultiSelectWithFalse() {
    let input = MultiChoiceInputTest.create_input().is_multi_select(false);

    assert_same(
        &Value::Bool(false),
        &entry(&input.to_array(), "isMultiSelect"),
    );
}

#[rstest]
#[case::style_expanded("expanded")]
#[case::style_normal("normal")]
fn testStyle(#[case] value: &str) {
    let input = MultiChoiceInputTest.create_input().style(value).unwrap();

    assert_same(&Value::from(value), &entry(&input.to_array(), "style"));
}

#[rstest]
#[case::style_expanded("expanded")]
#[case::style_normal("normal")]
fn testStyleThrowsWithUnknownStyle(#[case] value: &str) {
    // Upstream runs this test once per style and does not use it.
    let _ = value;

    let error = MultiChoiceInputTest
        .create_input()
        .style("red")
        .unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
}

#[test]
fn testToArray() {
    assert_same(
        &json(r#"{"@type":"MultichoiceInput"}"#),
        &Value::Array(MultiChoiceInputTest.create_input().to_array()),
    );
}
