//! Upstream: symfony/slack-notifier Tests/Block/SlackContextBlockTest.php

use php2rs_rustfony_slack_notifier::block::{SlackBlockInterface, SlackContextBlock};
use symfony_notifier::test::assert_same_array;

use super::{arr, assert_php_logic_exception};

#[test]
fn testCanBeInstantiated() {
    let mut context = SlackContextBlock::new();
    context
        .text("context text without emoji", false, false, false)
        .unwrap();
    context
        .text("context text verbatim", true, false, true)
        .unwrap();
    context
        .image("https://example.com/image.jpg", "an image")
        .unwrap();
    context.id("context_id");

    assert_same_array(
        arr(r#"{
            "type": "context",
            "elements": [
                {"type": "plain_text", "text": "context text without emoji", "emoji": false},
                {"type": "mrkdwn", "text": "context text verbatim", "verbatim": true},
                {"type": "image", "image_url": "https://example.com/image.jpg", "alt_text": "an image"}
            ],
            "block_id": "context_id"
        }"#),
        context.to_array(),
    );
}

#[test]
fn testThrowsWhenElementsLimitReached() {
    let mut context = SlackContextBlock::new();
    for i in 0..10 {
        let text = i.to_string();
        if 0 == i % 2 {
            context.text(&text, true, true, false).unwrap();
        } else {
            context.image(&text, &text).unwrap();
        }
    }

    let error = context.text("fail", true, true, false).unwrap_err();
    assert_php_logic_exception(&error, "Maximum number of elements should not exceed 10.");
}
