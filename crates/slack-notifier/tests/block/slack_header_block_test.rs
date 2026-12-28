//! Upstream: symfony/slack-notifier Tests/Block/SlackHeaderBlockTest.php

use php2rs_rustfony_slack_notifier::block::{SlackBlockInterface, SlackHeaderBlock};
use symfony_notifier::test::assert_same_array;

use super::arr;

const LENGTH_EXCEPTION: &str = "Symfony\\Component\\Notifier\\Exception\\LengthException";

#[test]
fn testCanBeInstantiated() {
    let mut header = SlackHeaderBlock::new("header text").unwrap();
    header.id("header_id").unwrap();

    assert_same_array(
        arr(r#"{
            "type": "header",
            "text": {"type": "plain_text", "text": "header text"},
            "block_id": "header_id"
        }"#),
        header.to_array(),
    );
}

#[test]
fn testThrowsWhenTextExceedsCharacterLimit() {
    let error = SlackHeaderBlock::new(&"h".repeat(151)).unwrap_err();

    assert!(error.is_a(LENGTH_EXCEPTION));
    assert_eq!(
        "Maximum length for the text is 150 characters.",
        error.message()
    );
}

#[test]
fn testThrowsWhenBlockIdExceedsCharacterLimit() {
    let mut header = SlackHeaderBlock::new("header").unwrap();
    let error = header.id(&"h".repeat(256)).unwrap_err();

    assert!(error.is_a(LENGTH_EXCEPTION));
    assert_eq!(
        "Maximum length for the block id is 255 characters.",
        error.message()
    );
}
