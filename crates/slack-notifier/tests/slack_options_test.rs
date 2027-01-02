//! Upstream: symfony/slack-notifier Tests/SlackOptionsTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_slack_notifier::SlackOptions;
use php2rs_rustfony_slack_notifier::block::{SlackDividerBlock, SlackSectionBlock};
use rstest::rstest;
use symfony_notifier::Notification;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::notification::NotificationException;
use symfony_notifier::test::assert_same_array;
use symfony_notifier::transport::http_support::{get, text};

use crate::block::arr;

const LOGIC_EXCEPTION: &str = "Symfony\\Component\\Notifier\\Exception\\LogicException";

/// `array_map(static fn () => ['type' => 'divider'], range(0, $last))`.
fn dividers(last: usize) -> PhpArray {
    let mut options = PhpArray::new();
    options.insert(
        "blocks",
        Value::Array(PhpArray::list(
            (0..=last).map(|_| Value::Array(arr(r#"{"type": "divider"}"#))),
        )),
    );
    options
}

fn blocks(options: &SlackOptions) -> PhpArray {
    match options.to_array().get(&"blocks".into()) {
        Some(Value::Array(blocks)) => blocks.clone(),
        other => panic!("no blocks: {other:?}"),
    }
}

// 'blocks containing 1 divider block' holds the block object itself in
// PHP; a PHP array here holds values only, so the block's toArray()
// stands for it.
#[rstest]
#[case::empty_is_allowed("[]", Some("[]"))]
#[case::always_unset_recipient_id(r#"{"recipient_id": "42"}"#, Some("[]"))]
#[case::blocks_containing_1_divider_block(
    r#"{"blocks": [{"type": "divider"}]}"#,
    Some(r#"{"blocks": [{"type": "divider"}]}"#)
)]
#[case::d0(r#"{"as_user": true}"#, None)]
#[case::d1(r#"{"icon_emoji": "foo"}"#, None)]
#[case::d2(r#"{"icon_url": "https://symfony.com"}"#, None)]
#[case::d3(r#"{"link_names": true}"#, None)]
#[case::d4(r#"{"mrkdwn": true}"#, None)]
#[case::d5(r#"{"parse": "bar"}"#, None)]
#[case::d6(r#"{"unfurl_links": true}"#, None)]
#[case::d7(r#"{"unfurl_media": true}"#, None)]
#[case::d8(r#"{"username": "baz"}"#, None)]
#[case::d9(r#"{"thread_ts": "1503435956.000247"}"#, None)]
fn testToArray(#[case] options: &str, #[case] expected: Option<&str>) {
    let expected = arr(expected.unwrap_or(options));
    assert_same_array(
        expected,
        SlackOptions::new(arr(options)).unwrap().to_array(),
    );
}

#[rstest]
#[case::d0(None, SlackOptions::default())]
#[case::d1(None, SlackOptions::new(arr(r#"{"recipient_id": null}"#)).unwrap())]
#[case::d2(Some("foo"), SlackOptions::default().recipient("foo"))]
#[case::d3(Some("foo"), SlackOptions::new(arr(r#"{"recipient_id": "foo"}"#)).unwrap())]
fn testGetRecipientId(#[case] expected: Option<&str>, #[case] options: SlackOptions) {
    assert_eq!(expected.map(str::to_owned), options.recipient_id());
}

#[rstest]
#[case::d0(|o: SlackOptions| o.as_user(true), "as_user", Value::Bool(true))]
#[case::d1(|o: SlackOptions| o.icon_emoji("foo"), "icon_emoji", Value::from("foo"))]
#[case::d2(|o: SlackOptions| o.icon_url("https://symfony.com"), "icon_url", Value::from("https://symfony.com"))]
#[case::d3(|o: SlackOptions| o.link_names(true), "link_names", Value::Bool(true))]
#[case::d4(|o: SlackOptions| o.mrkdwn(true), "mrkdwn", Value::Bool(true))]
#[case::d5(|o: SlackOptions| o.parse("bar"), "parse", Value::from("bar"))]
#[case::d6(|o: SlackOptions| o.unfurl_links(true), "unfurl_links", Value::Bool(true))]
#[case::d7(|o: SlackOptions| o.unfurl_media(true), "unfurl_media", Value::Bool(true))]
#[case::d8(|o: SlackOptions| o.username("baz"), "username", Value::from("baz"))]
#[case::d9(|o: SlackOptions| o.thread_ts("1503435956.000247"), "thread_ts", Value::from("1503435956.000247"))]
fn testSet(
    #[case] method: fn(SlackOptions) -> SlackOptions,
    #[case] options_key: &str,
    #[case] value: Value,
) {
    let options = method(SlackOptions::default());

    assert!(
        value.identical(
            &options
                .to_array()
                .get(&options_key.into())
                .cloned()
                .unwrap_or_default()
        )
    );
}

#[test]
fn testSetBlock() {
    let options = SlackOptions::default()
        .block(&SlackDividerBlock::new())
        .unwrap();

    assert_same_array(arr(r#"[{"type": "divider"}]"#), blocks(&options));
}

#[rstest]
#[case::without_content_without_exception(
    r#"{
        "icon_emoji": "🌧️",
        "blocks": [
            {"type": "section", "text": {"type": "mrkdwn", "text": "Hi!", "verbatim": false}}
        ]
    }"#,
    ""
)]
#[case::with_content_without_exception(
    r#"{
        "icon_emoji": "🌧️",
        "blocks": [
            {"type": "section", "text": {"type": "mrkdwn", "text": "Hi!", "verbatim": false}},
            {"type": "section", "text": {"type": "mrkdwn", "text": "Content here ...", "verbatim": false}}
        ]
    }"#,
    "Content here ..."
)]
fn testFromNotification(#[case] expected: &str, #[case] content: &str) {
    let notification = Arc::new(Notification::new("Hi!", &[]));
    notification.emoji("🌧️");
    if !content.is_empty() {
        notification.content(content);
    }

    let options = SlackOptions::from_notification(&notification);

    assert_same_array(arr(expected), options.to_array());
}

#[test]
fn testConstructWithMaximumBlocks() {
    let options = SlackOptions::new(dividers(49)).unwrap();

    assert_eq!(50, blocks(&options).len());
}

#[test]
fn testConstructThrowsWithTooManyBlocks() {
    let error = SlackOptions::new(dividers(50)).unwrap_err();

    assert!(error.is_a(LOGIC_EXCEPTION));
    assert_eq!(
        "Maximum number of \"blocks\" has been reached (50).",
        error.message()
    );
}

#[test]
fn testAddMaximumBlocks() {
    let mut options = SlackOptions::default();
    for _ in 0..50 {
        options = options.block(&SlackSectionBlock::new()).unwrap();
    }

    assert_eq!(50, blocks(&options).len());
}

#[test]
fn testThrowsWhenBlocksLimitReached() {
    let mut options = SlackOptions::default();
    for _ in 0..50 {
        options = options.block(&SlackSectionBlock::new()).unwrap();
    }

    let error = options.block(&SlackSectionBlock::new()).unwrap_err();
    assert!(error.is_a(LOGIC_EXCEPTION));
    assert_eq!(
        "Maximum number of \"blocks\" has been reached (50).",
        error.message()
    );
}

#[test]
fn testFromNotificationTruncatesLongTexts() {
    let notification = Notification::from_throwable(
        NotificationException {
            class: "RuntimeException".to_owned(),
            message: "é".repeat(3000),
        },
        &[],
    );
    notification.subject(&"é".repeat(3001));
    notification.content(&"é".repeat(3000));

    let blocks = Value::Array(blocks(&SlackOptions::from_notification(&notification)));
    let block_text = |index: i64| text(get(get(get(&blocks, index), "text"), "text"));

    assert_eq!(format!("{}…", "é".repeat(2999)), block_text(0));
    assert_eq!("é".repeat(3000), block_text(1));
    let exception = block_text(3);
    assert_eq!(3000, exception.chars().count());
    assert!(exception.starts_with("RuntimeException: éé"));
    assert!(exception.ends_with("é…"));
}
