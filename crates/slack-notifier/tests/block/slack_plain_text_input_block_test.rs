//! Upstream: symfony/slack-notifier Tests/Block/SlackPlainTextInputBlockTest.php

use php2rs_rustfony_slack_notifier::block::{SlackBlockInterface, SlackPlainTextInputBlock};
use symfony_notifier::test::assert_same_array;

use super::arr;

fn assert_length_exception(
    message: &str,
    block: symfony_notifier::Result<SlackPlainTextInputBlock>,
) {
    let error = block.unwrap_err();

    assert!(error.is_a("LengthException"));
    assert_eq!(message, error.message());
}

#[test]
fn testCanBeInstantiatedWithPlaceholder() {
    let block = SlackPlainTextInputBlock::new(
        "Time spent",
        "time_spent_input",
        Some("Enter some text here"),
    )
    .unwrap();

    assert_same_array(
        arr(r#"{
            "type": "input",
            "element": {
                "type": "plain_text_input",
                "action_id": "time_spent_input",
                "placeholder": {"type": "plain_text", "text": "Enter some text here"}
            },
            "label": {"type": "plain_text", "text": "Time spent"}
        }"#),
        block.to_array(),
    );
}

#[test]
fn testCanBeInstantiatedWithoutPlaceholder() {
    let block = SlackPlainTextInputBlock::new("Time spent", "time_spent_input", None).unwrap();

    assert_same_array(
        arr(r#"{
            "type": "input",
            "element": {"type": "plain_text_input", "action_id": "time_spent_input"},
            "label": {"type": "plain_text", "text": "Time spent"}
        }"#),
        block.to_array(),
    );
}

#[test]
fn testThrowsWhenLabelExceedsCharacterLimit() {
    assert_length_exception(
        "Maximum length for the label text is 150 characters.",
        SlackPlainTextInputBlock::new(&"a".repeat(151), "time_spent_input", None),
    );
}

#[test]
fn testThrowsWhenActionIdExceedsCharacterLimit() {
    assert_length_exception(
        "Maximum length for the action ID is 255 characters.",
        SlackPlainTextInputBlock::new("Time spent", &"a".repeat(256), None),
    );
}

#[test]
fn testThrowsWhenPlaceholderExceedsCharacterLimit() {
    assert_length_exception(
        "Maximum length for the placeholder text is 150 characters.",
        SlackPlainTextInputBlock::new("Time spent", "time_spent_input", Some(&"a".repeat(151))),
    );
}
