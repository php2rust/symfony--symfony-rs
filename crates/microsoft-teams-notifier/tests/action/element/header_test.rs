//! Upstream: symfony/microsoft-teams-notifier Tests/Action/Element/HeaderTest.php

use php_value::Value;
use symfony_microsoft_teams_notifier::action::element::Header;

use crate::{assert_same, entry};

#[test]
fn testName() {
    let value = "My name";
    let action = Header::new().name(value);

    assert_same(&Value::from(value), &entry(&action.to_array(), "name"));
}

#[test]
fn testValue() {
    let value = "The value...";
    let action = Header::new().value(value);

    assert_same(&Value::from(value), &entry(&action.to_array(), "value"));
}
