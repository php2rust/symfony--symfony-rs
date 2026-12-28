//! Upstream: symfony/slack-notifier Tests/Block/SlackSectionBlockTest.php

use php2rs_rustfony_slack_notifier::block::{
    SlackBlockInterface, SlackImageBlockElement, SlackSectionBlock,
};
use symfony_notifier::test::assert_same_array;

use super::{arr, assert_php_logic_exception};

#[test]
fn testCanBeInstantiated() {
    let mut section = SlackSectionBlock::new();
    section.text("section text", true, true, false);
    section.field("section field", true, true, false).unwrap();
    section
        .field("section field with verbatim", true, true, false)
        .unwrap();
    section
        .field(
            "section field in plain text with verbatim",
            false,
            true,
            true,
        )
        .unwrap();
    section.accessory(&SlackImageBlockElement::new(
        "https://example.com/image.jpg",
        "an image",
    ));

    assert_same_array(
        arr(r#"{
            "type": "section",
            "text": {"type": "mrkdwn", "text": "section text", "verbatim": false},
            "fields": [
                {"type": "mrkdwn", "text": "section field", "verbatim": false},
                {"type": "mrkdwn", "text": "section field with verbatim", "verbatim": false},
                {"type": "plain_text", "text": "section field in plain text with verbatim", "emoji": true}
            ],
            "accessory": {"type": "image", "image_url": "https://example.com/image.jpg", "alt_text": "an image"}
        }"#),
        section.to_array(),
    );
}

#[test]
fn testThrowsWhenFieldsLimitReached() {
    let mut section = SlackSectionBlock::new();
    for i in 0..10 {
        section.field(&i.to_string(), true, true, false).unwrap();
    }

    let error = section.field("fail", true, true, false).unwrap_err();
    assert_php_logic_exception(&error, "Maximum number of fields should not exceed 10.");
}
