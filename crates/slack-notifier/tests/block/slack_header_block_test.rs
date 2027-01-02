//! Upstream: symfony/slack-notifier Tests/Block/SlackHeaderBlockTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_slack_notifier::block::{SlackBlockInterface, SlackHeaderBlock};
use symfony_notifier::test::assert_same_array;
use symfony_notifier::transport::http_support::get;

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

#[test]
fn testAcceptsMultibyteTextUpToCharacterLimit() {
    let text = "é".repeat(150);
    let header = Value::Array(SlackHeaderBlock::new(&text).unwrap().to_array());

    assert!(Value::from(text).identical(get(get(&header, "text"), "text")));
}

#[test]
fn testAcceptsMultibyteBlockIdUpToCharacterLimit() {
    let id = "é".repeat(255);
    let mut header = SlackHeaderBlock::new("header").unwrap();
    header.id(&id).unwrap();

    assert!(Value::from(id).identical(get(&Value::Array(header.to_array()), "block_id")));
}
