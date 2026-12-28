//! Upstream: symfony/microsoft-teams-notifier Tests/Action/OpenUriActionTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_microsoft_teams_notifier::action::{ActionInterface, OpenUriAction};
use rstest::rstest;

use crate::{assert_same, entry, json};

#[test]
fn testName() {
    let value = "My name";
    let action = OpenUriAction::new().name(value);

    assert_same(&Value::from(value), &entry(&action.to_array(), "name"));
}

#[test]
fn testTargetWithDefaultValue() {
    let action = OpenUriAction::new().target("URI", "default").unwrap();

    assert_same(
        &json(r#"[{"os":"default","uri":"URI"}]"#),
        &entry(&action.to_array(), "targets"),
    );
}

#[rstest]
#[case::os_android("android")]
#[case::os_default("default")]
#[case::os_ios("iOS")]
#[case::os_windows("windows")]
fn testTarget(#[case] os: &str) {
    let action = OpenUriAction::new().target("URI", os).unwrap();

    assert_same(
        &json(&format!(r#"[{{"os":"{os}","uri":"URI"}}]"#)),
        &entry(&action.to_array(), "targets"),
    );
}

#[test]
fn testTargetThrowsWithUnknownOperatingSystem() {
    let error = OpenUriAction::new().target("URI", "FOO").unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
}

#[test]
fn testToArray() {
    assert_same(
        &json(r#"{"@type":"OpenUri"}"#),
        &Value::Array(OpenUriAction::new().to_array()),
    );
}
