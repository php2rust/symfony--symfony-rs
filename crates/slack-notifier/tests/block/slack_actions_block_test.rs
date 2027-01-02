//! Upstream: symfony/slack-notifier Tests/Block/SlackActionsBlockTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_slack_notifier::block::{SlackActionsBlock, SlackBlockInterface};
use symfony_notifier::test::assert_same_array;
use symfony_notifier::transport::http_support::get;

use super::{arr, assert_php_logic_exception};

#[test]
fn testCanBeInstantiated() {
    let mut actions = SlackActionsBlock::new();
    actions
        .button(
            "first button text",
            Some("https://example.org"),
            None,
            Some("test-value"),
            None,
        )
        .unwrap()
        .button(
            "second button text",
            Some("https://example.org/slack"),
            Some("danger"),
            None,
            None,
        )
        .unwrap()
        .button("third button text", None, None, Some("test-value-3"), None)
        .unwrap()
        .button(
            "fourth button text",
            None,
            None,
            Some("test-value-4"),
            Some(arr(r#"{
                "title": {"type": "plain_text", "text": "test-confirm-title-4"},
                "text": {"type": "plain_text", "text": "test-confirm-text-4"},
                "confirm": {"type": "plain_text", "text": "test-confirm-confirm-4"},
                "deny": {"type": "plain_text", "text": "test-confirm-deny-4"},
                "style": "danger"
            }"#)),
        )
        .unwrap();

    assert_same_array(
        arr(r#"{
            "type": "actions",
            "elements": [
                {
                    "type": "button",
                    "text": {"type": "plain_text", "text": "first button text"},
                    "url": "https://example.org",
                    "value": "test-value"
                },
                {
                    "type": "button",
                    "text": {"type": "plain_text", "text": "second button text"},
                    "url": "https://example.org/slack",
                    "style": "danger"
                },
                {
                    "type": "button",
                    "text": {"type": "plain_text", "text": "third button text"},
                    "value": "test-value-3"
                },
                {
                    "type": "button",
                    "text": {"type": "plain_text", "text": "fourth button text"},
                    "value": "test-value-4",
                    "confirm": {
                        "title": {"type": "plain_text", "text": "test-confirm-title-4"},
                        "text": {"type": "plain_text", "text": "test-confirm-text-4"},
                        "confirm": {"type": "plain_text", "text": "test-confirm-confirm-4"},
                        "deny": {"type": "plain_text", "text": "test-confirm-deny-4"},
                        "style": "danger"
                    }
                }
            ]
        }"#),
        actions.to_array(),
    );
}

#[test]
fn testThrowsWhenFieldsLimitReached() {
    let mut section = SlackActionsBlock::new();
    for i in 0..25 {
        let i = i.to_string();
        section.button(&i, Some(&i), None, None, None).unwrap();
    }

    let error = section
        .button("fail", Some("fail"), None, None, None)
        .unwrap_err();
    assert_php_logic_exception(&error, "Maximum number of buttons should not exceed 25.");
}

#[test]
fn testButtonPreservesZeroValue() {
    let mut actions = SlackActionsBlock::new();
    actions
        .button("Reject", None, None, Some("0"), None)
        .unwrap();

    let options = Value::Array(actions.to_array());
    assert!(Value::from("0").identical(get(get(get(&options, "elements"), 0), "value")));
}
