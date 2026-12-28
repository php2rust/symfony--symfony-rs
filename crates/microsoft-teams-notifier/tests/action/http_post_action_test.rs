//! Upstream: symfony/microsoft-teams-notifier Tests/Action/HttpPostActionTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_microsoft_teams_notifier::action::element::Header;
use php2rs_rustfony_microsoft_teams_notifier::action::{ActionInterface, HttpPostAction};

use crate::{assert_count, assert_same, entry, json};

#[test]
fn testName() {
    let value = "My name";
    let action = HttpPostAction::new().name(value);

    assert_same(&Value::from(value), &entry(&action.to_array(), "name"));
}

#[test]
fn testTarget() {
    let value = "https://symfony.com";
    let action = HttpPostAction::new().target(value);

    assert_same(&Value::from(value), &entry(&action.to_array(), "target"));
}

#[test]
fn testHeader() {
    let header = Header::new().name("Header-Name").value("Header-Value");

    let action = HttpPostAction::new().header(&header);

    assert_count(1, &entry(&action.to_array(), "headers"));
    assert_same(
        &json(r#"[{"name":"Header-Name","value":"Header-Value"}]"#),
        &entry(&action.to_array(), "headers"),
    );
}

#[test]
fn testBody() {
    let value = "content";
    let action = HttpPostAction::new().body(value);

    assert_same(&Value::from(value), &entry(&action.to_array(), "body"));
}

#[test]
fn testBodyContentType() {
    let value = "application/json";
    let action = HttpPostAction::new().body_content_type(value);

    assert_same(
        &Value::from(value),
        &entry(&action.to_array(), "bodyContentType"),
    );
}

#[test]
fn testToArray() {
    assert_same(
        &json(r#"{"@type":"HttpPOST"}"#),
        &Value::Array(HttpPostAction::new().to_array()),
    );
}
