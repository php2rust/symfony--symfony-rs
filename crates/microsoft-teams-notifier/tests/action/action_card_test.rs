//! Upstream: symfony/microsoft-teams-notifier Tests/Action/ActionCardTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_microsoft_teams_notifier::action::input::{
    DateInput, InputInterface, MultiChoiceInput, TextInput,
};
use php2rs_rustfony_microsoft_teams_notifier::action::{
    ActionCard, ActionCardCompatibleActionInterface, ActionInterface, HttpPostAction, OpenUriAction,
};
use rstest::rstest;

use crate::{assert_count, assert_same, entry, json};

#[test]
fn testName() {
    let value = "My name";
    let action = ActionCard::new().name(value);

    assert_same(&Value::from(value), &entry(&action.to_array(), "name"));
}

#[rstest]
#[case::d0(r#"[{"@type":"DateInput"}]"#, Box::new(DateInput::new()))]
#[case::d1(r#"[{"@type":"TextInput"}]"#, Box::new(TextInput::new()))]
#[case::d2(r#"[{"@type":"MultichoiceInput"}]"#, Box::new(MultiChoiceInput::new()))]
fn testInput(#[case] expected: &str, #[case] input: Box<dyn InputInterface>) {
    let action = ActionCard::new().input(input.as_ref());

    assert_count(1, &entry(&action.to_array(), "inputs"));
    assert_same(&json(expected), &entry(&action.to_array(), "inputs"));
}

#[rstest]
#[case::d0(r#"[{"@type":"HttpPOST"}]"#, Box::new(HttpPostAction::new()))]
#[case::d1(r#"[{"@type":"OpenUri"}]"#, Box::new(OpenUriAction::new()))]
fn testAction(
    #[case] expected: &str,
    #[case] action: Box<dyn ActionCardCompatibleActionInterface>,
) {
    let section = ActionCard::new().action(action.as_ref());

    assert_count(1, &entry(&section.to_array(), "actions"));
    assert_same(&json(expected), &entry(&section.to_array(), "actions"));
}

#[test]
fn testToArray() {
    assert_same(
        &json(r#"{"@type":"ActionCard"}"#),
        &Value::Array(ActionCard::new().to_array()),
    );
}
