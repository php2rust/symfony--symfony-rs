//! Upstream: symfony/microsoft-teams-notifier Tests/Action/InvokeAddInCommandActionTest.php

use php_value::{PhpArray, Value};
use symfony_microsoft_teams_notifier::action::{ActionInterface, InvokeAddInCommandAction};

use crate::{assert_same, entry, json};

#[test]
fn testName() {
    let value = "My name";
    let action = InvokeAddInCommandAction::new().name(value);

    assert_same(&Value::from(value), &entry(&action.to_array(), "name"));
}

#[test]
fn testAddInId() {
    let value = "1234";
    let action = InvokeAddInCommandAction::new().add_in_id(value);

    assert_same(&Value::from(value), &entry(&action.to_array(), "addInId"));
}

#[test]
fn testDesktopCommandId() {
    let value = "324";
    let action = InvokeAddInCommandAction::new().desktop_command_id(value);

    assert_same(
        &Value::from(value),
        &entry(&action.to_array(), "desktopCommandId"),
    );
}

#[test]
fn testInitializationContext() {
    let value = PhpArray::from_iter([("foo", Value::from("bar"))]);

    let action = InvokeAddInCommandAction::new().initialization_context(value.clone());

    assert_same(
        &Value::Array(value),
        &entry(&action.to_array(), "initializationContext"),
    );
}

#[test]
fn testToArray() {
    assert_same(
        &json(r#"{"@type":"InvokeAddInCommand"}"#),
        &Value::Array(InvokeAddInCommandAction::new().to_array()),
    );
}
