//! Upstream: symfony/microsoft-teams-notifier Tests/Section/Field/FactTest.php

use php_value::Value;
use symfony_microsoft_teams_notifier::section::field::Fact;

use crate::{assert_same, entry};

#[test]
fn testName() {
    let value = "Current version";
    let field = Fact::new().name(value);

    assert_same(&Value::from(value), &entry(&field.to_array(), "name"));
}

#[test]
fn testTitle() {
    let value = "5.3";
    let field = Fact::new().value(value);

    assert_same(&Value::from(value), &entry(&field.to_array(), "value"));
}
