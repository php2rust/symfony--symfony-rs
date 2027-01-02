//! Upstream: symfony/telegram-notifier Tests/TelegramOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_telegram_notifier::TelegramOptions;
use php2rs_rustfony_telegram_notifier::reply::markup::button::{
    InlineKeyboardButton, KeyboardButton,
};
use php2rs_rustfony_telegram_notifier::reply::markup::{InlineKeyboardMarkup, ReplyKeyboardMarkup};
use rstest::rstest;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;
use symfony_notifier::test::http::json_encode;

/// The options are a by-value builder: `assertSame($options,
/// $returnedOptions)` (the fluent setter returns the same object) holds by
/// construction.
#[rstest]
#[case::cache_time_equals_1(1)]
#[case::cache_time_equals_2(2)]
#[case::cache_time_equals_10(10)]
fn testAnswerCallbackQueryWithCacheTime(#[case] cache_time: i64) {
    let options = TelegramOptions::default();

    let options = options.answer_callback_query("123", true, cache_time);

    assert_same_array(
        PhpArray::from_iter([
            ("callback_query_id", Value::from("123")),
            ("show_alert", Value::Bool(true)),
            ("cache_time", Value::Int(cache_time)),
        ]),
        options.to_array(),
    );
}

#[rstest]
#[case::cache_time_equals_0(0)]
#[case::cache_time_equals_minus_1(-1)]
#[case::cache_time_equals_minus_10(-10)]
fn testAnswerCallbackQuery(#[case] cache_time: i64) {
    let options = TelegramOptions::default();

    let options = options.answer_callback_query("123", true, cache_time);

    assert_same_array(
        PhpArray::from_iter([
            ("callback_query_id", Value::from("123")),
            ("show_alert", Value::Bool(true)),
        ]),
        options.to_array(),
    );
}

#[test]
fn testEdit() {
    let options = TelegramOptions::default().edit(123);

    assert_same_array(
        PhpArray::from_iter([("message_id", Value::Int(123))]),
        options.to_array(),
    );
}

#[test]
fn testEditCaption() {
    let options = TelegramOptions::default().edit_caption(123);

    assert_same_array(
        PhpArray::from_iter([
            ("message_id", Value::Int(123)),
            ("edit_caption", Value::Bool(true)),
        ]),
        options.to_array(),
    );
}

#[test]
fn testTelegramOptions() {
    let options = TelegramOptions::new(PhpArray::from_iter([
        ("chat_id", Value::from("123456")),
        ("parse_mode", Value::from("HTML")),
    ]));

    assert_same_array(
        PhpArray::from_iter([
            ("chat_id", Value::from("123456")),
            ("parse_mode", Value::from("HTML")),
        ]),
        options.to_array(),
    );

    assert_eq!(Some("123456".to_owned()), options.recipient_id());
}

#[test]
fn testTelegramOptionsWithAllMethods() {
    let options = TelegramOptions::default()
        .chat_id("123456")
        .parse_mode(TelegramOptions::PARSE_MODE_MARKDOWN_V2)
        .disable_web_page_preview(true)
        .disable_notification(true)
        .reply_to(789);

    let expected = PhpArray::from_iter([
        ("chat_id", Value::from("123456")),
        ("parse_mode", Value::from("MarkdownV2")),
        ("disable_web_page_preview", Value::Bool(true)),
        ("disable_notification", Value::Bool(true)),
        ("reply_to_message_id", Value::Int(789)),
    ]);

    assert_same_array(expected, options.to_array());
    assert_eq!(Some("123456".to_owned()), options.recipient_id());
}

#[test]
fn testParseModeConstants() {
    assert_eq!("HTML", TelegramOptions::PARSE_MODE_HTML);
    assert_eq!("Markdown", TelegramOptions::PARSE_MODE_MARKDOWN);
    assert_eq!("MarkdownV2", TelegramOptions::PARSE_MODE_MARKDOWN_V2);
}

#[test]
fn testWithReplyMarkup() {
    let button1 = InlineKeyboardButton::new("Button 1").url("https://example.com");

    let button2 = InlineKeyboardButton::new("Button 2").callback_data("callback_2");

    let markup = InlineKeyboardMarkup::new().inline_keyboard(&[button1, button2]);

    let options = TelegramOptions::default()
        .chat_id("123456")
        .reply_markup(&markup);

    let expected = PhpArray::from_iter([
        ("chat_id", Value::from("123456")),
        (
            "reply_markup",
            Value::Array(PhpArray::from_iter([(
                "inline_keyboard",
                Value::Array(PhpArray::list([Value::Array(PhpArray::list([
                    Value::Array(PhpArray::from_iter([
                        ("text", Value::from("Button 1")),
                        ("url", Value::from("https://example.com")),
                    ])),
                    Value::Array(PhpArray::from_iter([
                        ("text", Value::from("Button 2")),
                        ("callback_data", Value::from("callback_2")),
                    ])),
                ]))])),
            )])),
        ),
    ]);

    assert_same_array(expected, options.to_array());
}

#[test]
fn testOptionsChaining() {
    let options = TelegramOptions::default();

    let result = options
        .chat_id("987654")
        .parse_mode(TelegramOptions::PARSE_MODE_HTML)
        .disable_notification(false);

    assert_same_array(
        PhpArray::from_iter([
            ("chat_id", Value::from("987654")),
            ("parse_mode", Value::from("HTML")),
            ("disable_notification", Value::Bool(false)),
        ]),
        result.to_array(),
    );
}

#[test]
fn testEmptyOptions() {
    let options = TelegramOptions::default();

    assert_same_array(PhpArray::new(), options.to_array());
    assert_eq!(None, options.recipient_id());
}

#[test]
fn testWithPollButton() {
    let markup = ReplyKeyboardMarkup::new().keyboard(&[
        KeyboardButton::new("Share contact").request_contact(true),
        KeyboardButton::new("Create quiz").request_poll_type("quiz"),
    ]);

    let options = TelegramOptions::default().reply_markup(&markup).to_array();

    assert_eq!(
        r#"{"reply_markup":{"keyboard":[[{"text":"Share contact","request_contact":true},{"text":"Create quiz","request_poll":{"type":"quiz"}}]]}}"#,
        json_encode(&Value::Array(options))
    );
}
