//! Upstream: symfony/telegram-notifier Tests/TelegramTransportTest.php

use std::fmt::Write as _;
use std::sync::{Arc, Mutex, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_telegram_notifier::reply::markup::button::InlineKeyboardButton;
use php2rs_rustfony_telegram_notifier::reply::markup::{ForceReply, InlineKeyboardMarkup};
use php2rs_rustfony_telegram_notifier::{TelegramOptions, TelegramTransport};
use rstest::rstest;
use symfony_http_client::http_client_trait::BodyCallback;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_http_client::{MockBody, MockHttpClient, MockResponse};
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Requests, Returned, callback_client, json_response, mock_client, mock_response,
    recording_client, responses_client,
};
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::{at, get, text};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

/// `Fixtures/image.png` (a 1x1 PNG), written to a temporary file because
/// the repository holds no binary files.
const IMAGE_PNG: [u8; 70] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0xf8, 0xcf, 0x50,
    0x0f, 0x00, 0x03, 0x86, 0x01, 0x80, 0x5a, 0x34, 0x7d, 0x6b, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// `FIXTURE_FILE`: the path of `image.png`.
fn fixture_file() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("telegram-notifier-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("image.png");
        std::fs::write(&path, IMAGE_PNG).unwrap();
        path.to_str().unwrap().to_owned()
    })
}

/// `createTransport($client, $channel, $disableHttps)`.
fn create_transport_with(
    client: Option<SharedHttpClient>,
    channel: Option<&str>,
    disable_https: bool,
) -> TelegramTransport {
    TelegramTransport::new(
        "token",
        channel,
        Some(client.unwrap_or_else(mock_client)),
        None,
        disable_https,
    )
    .unwrap()
}

fn create_transport(client: Option<SharedHttpClient>) -> TelegramTransport {
    create_transport_with(client, None, false)
}

/// A JSON value from a literal.
fn json(literal: &str) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(literal.as_bytes(), 512, false).unwrap()
}

/// `json_decode($options['body'], true)`.
fn json_body(options: &PhpArray) -> Value {
    json(&text(at(options, "body")))
}

/// `assertEqualsCanonicalizing($expected, $actual)` of two arrays: the same
/// pairs, in any order.
fn assert_equals_canonicalizing(expected: &Value, actual: &Value) {
    assert_eq!(
        std::cmp::Ordering::Equal,
        php2rs_compatibility_tools::value::ops::compare(expected, actual),
        "{expected:?} != {actual:?}"
    );
}

/// The `200` reply of a sent message: `{"ok": true, "result":
/// {"message_id": 1, ...}}`. Upstream adds fields of the sent media
/// (`$responseContent`); the transport reads only `message_id`.
fn sent_response() -> Returned {
    Returned::Response(json_response(
        &json(
            r#"{"ok": true, "result": {"message_id": 1, "from": {"id": 12345678, "first_name": "YourBot", "username": "YourBot"}, "chat": {"id": 1234567890, "first_name": "John", "last_name": "Doe", "username": "JohnDoe", "type": "private"}, "date": 1459958199, "text": "Hello from Bot!"}}"#,
        ),
        200,
    ))
}

/// `$transport->send($message)`, then the checks on the sent message.
fn assert_sent(transport: &TelegramTransport, message: &SharedMessage) {
    let sent_message = transport.send(message).unwrap().unwrap();

    assert_eq!(Some("1".to_owned()), sent_message.get_message_id());
    assert_eq!(
        "telegram://api.telegram.org?channel=testChannel",
        sent_message.get_transport()
    );
}

#[rstest]
#[case::d0("telegram://api.telegram.org", create_transport(None))]
#[case::d1(
    "telegram://api.telegram.org?channel=testChannel",
    create_transport_with(None, Some("testChannel"), false)
)]
#[case::d2(
    "telegram://api.telegram.org?ssl=false",
    create_transport_with(None, None, true)
)]
#[case::d3(
    "telegram://api.telegram.org?channel=testChannel&ssl=false",
    create_transport_with(None, Some("testChannel"), true)
)]
fn testToString(#[case] expected: &str, #[case] transport: TelegramTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: TelegramTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: TelegramTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: TelegramTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport(None));
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None));
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport(None));
}

/// The error of a send to a client that replies `$body` with `$httpCode`.
fn error_of(body: &str, http_code: i64, message: &SharedMessage) -> symfony_notifier::Error {
    let client = responses_client(vec![mock_response(body, http_code)]);
    let transport = create_transport_with(Some(client), Some("testChannel"), false);

    let error = transport.send(message).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    error
}

#[test]
fn testSendWithErrorResponseThrowsTransportException() {
    let error = error_of(
        r#"{"description":"testDescription","error_code":400}"#,
        400,
        &chat("testMessage"),
    );

    let message = error.message();
    assert!(
        message.contains("post") && message.contains("testDescription") && message.contains("400"),
        "{message}"
    );
}

#[test]
fn testSendWithErrorResponseThrowsTransportExceptionForEdit() {
    let error = error_of(
        r#"{"description":"testDescription","error_code":404}"#,
        400,
        &chat_with("testMessage", options(TelegramOptions::default().edit(123))),
    );

    let message = error.message();
    assert!(
        message.contains("edit") && message.contains("testDescription") && message.contains("404"),
        "{message}"
    );
}

#[test]
fn testSendWithOptions() {
    let expected_body =
        json(r#"{"chat_id": "testChannel", "text": "testMessage", "parse_mode": "MarkdownV2"}"#);

    let client = callback_client(move |_method, url, options| {
        assert!(url.ends_with("/sendMessage"), "{url}");
        assert_equals_canonicalizing(&expected_body, &json_body(options));

        sent_response()
    });

    let transport = create_transport_with(Some(client), Some("testChannel"), false);

    assert_sent(&transport, &chat("testMessage"));
}

#[test]
fn testSendWithOptionForEditMessage() {
    let client = callback_client(|_method, url, options| {
        assert!(url.ends_with("/editMessageText"), "{url}");
        assert_equals_canonicalizing(
            &json(
                r#"{"chat_id": "testChannel", "message_id": 123, "text": "testMessage", "parse_mode": "MarkdownV2"}"#,
            ),
            &json_body(options),
        );

        sent_response()
    });

    let transport = create_transport_with(Some(client), Some("testChannel"), false);
    transport
        .send(&chat_with(
            "testMessage",
            options(TelegramOptions::default().edit(123)),
        ))
        .unwrap();
}

/// Sends `subject` for `testChannel`; `check` gets the request's JSON body,
/// and the URL must end with `/{method}`.
fn send_edit(
    subject: &str,
    message_options: TelegramOptions,
    method: &'static str,
    check: impl Fn(&PhpArray) + Send + Sync + 'static,
) {
    let client = callback_client(move |_method, url, options| {
        assert!(url.ends_with(&format!("/{method}")), "{url}");
        let Value::Array(body) = json_body(options) else {
            panic!("no JSON object");
        };
        check(&body);

        sent_response()
    });

    create_transport_with(Some(client), Some("testChannel"), false)
        .send(&chat_with(subject, options(message_options)))
        .unwrap();
}

#[rstest]
#[case::photo_by_http_url(TelegramOptions::default().edit(123).photo("https://localhost/photo.png"), "photo", "https://localhost/photo.png")]
#[case::photo_by_file_id(TelegramOptions::default().edit(123).photo("ABCDEF"), "photo", "ABCDEF")]
#[case::video_by_http_url(TelegramOptions::default().edit(123).video("https://localhost/video.mp4"), "video", "https://localhost/video.mp4")]
#[case::video_by_file_id(TelegramOptions::default().edit(123).video("ABCDEF"), "video", "ABCDEF")]
#[case::document_by_http_url(TelegramOptions::default().edit(123).document("https://localhost/document.odt"), "document", "https://localhost/document.odt")]
#[case::document_by_file_id(TelegramOptions::default().edit(123).document("ABCDEF"), "document", "ABCDEF")]
#[case::audio_by_http_url(TelegramOptions::default().edit(123).audio("https://localhost/audio.ogg"), "audio", "https://localhost/audio.ogg")]
#[case::audio_by_file_id(TelegramOptions::default().edit(123).audio("ABCDEF"), "audio", "ABCDEF")]
#[case::animation_by_http_url(TelegramOptions::default().edit(123).animation("https://localhost/animation.gif"), "animation", "https://localhost/animation.gif")]
#[case::animation_by_file_id(TelegramOptions::default().edit(123).animation("ABCDEF"), "animation", "ABCDEF")]
fn testSendWithOptionForEditMessageMedia(
    #[case] message_options: TelegramOptions,
    #[case] media_type: &'static str,
    #[case] media: &'static str,
) {
    send_edit(
        "testMessage",
        message_options,
        "editMessageMedia",
        move |body| {
            let expected = json(&format!(
                r#"{{"chat_id": "testChannel", "message_id": 123, "media": {{"type": "{media_type}", "media": "{media}", "caption": "testMessage", "parse_mode": "MarkdownV2"}}}}"#
            ));
            assert_equals_canonicalizing(&expected, &Value::Array(body.clone()));
        },
    );
}

#[test]
fn testSendWithOptionForEditMessageMediaEscapesCaptionOnce() {
    send_edit(
        "I contain a . and a !",
        TelegramOptions::default()
            .edit(123)
            .photo("https://localhost/photo.png"),
        "editMessageMedia",
        |body| {
            assert_eq!(
                &Value::from(r"I contain a \. and a \!"),
                get(at(body, "media"), "caption")
            );
            for key in ["caption", "photo", "parse_mode"] {
                assert!(!body.contains_key(&key.into()), "{key}");
            }
        },
    );
}

#[test]
fn testSendWithOptionForEditMessageCaption() {
    send_edit(
        "testMessage",
        TelegramOptions::default().edit_caption(123),
        "editMessageCaption",
        |body| {
            assert_equals_canonicalizing(
                &json(
                    r#"{"chat_id": "testChannel", "message_id": 123, "caption": "testMessage", "parse_mode": "MarkdownV2"}"#,
                ),
                &Value::Array(body.clone()),
            );
        },
    );
}

#[test]
fn testSendWithOptionForEditMessageMediaWithSpoiler() {
    send_edit(
        "testMessage",
        TelegramOptions::default()
            .edit(123)
            .photo("https://localhost/photo.png")
            .has_spoiler(true),
        "editMessageMedia",
        |body| {
            assert_eq!(&Value::Bool(true), get(at(body, "media"), "has_spoiler"));
            assert!(!body.contains_key(&"has_spoiler".into()));
        },
    );
}

#[test]
fn testSendWithOptionForEditMessageMediaKeepsReplyMarkupTopLevel() {
    let markup = InlineKeyboardMarkup::new()
        .inline_keyboard(&[InlineKeyboardButton::new("Click").callback_data("click")]);
    send_edit(
        "testMessage",
        TelegramOptions::default()
            .edit(123)
            .photo("https://localhost/photo.png")
            .reply_markup(&markup),
        "editMessageMedia",
        |body| {
            assert!(body.contains_key(&"reply_markup".into()));
            assert!(get(at(body, "media"), "reply_markup").is_null());
        },
    );
}

#[test]
fn testSendWithOptionForEditMessageCaptionWithHtmlParseModeDoesNotEscape() {
    send_edit(
        "I contain a . and a !",
        TelegramOptions::default()
            .parse_mode(TelegramOptions::PARSE_MODE_HTML)
            .edit_caption(123),
        "editMessageCaption",
        |body| {
            assert_equals_canonicalizing(
                &json(
                    r#"{"chat_id": "testChannel", "message_id": 123, "caption": "I contain a . and a !", "parse_mode": "HTML"}"#,
                ),
                &Value::Array(body.clone()),
            );
        },
    );
}

#[test]
fn testSendWithOptionForEditMessageMediaByLocalUploadThrows() {
    let client = callback_client(|_method, _url, _options| {
        panic!("Telegram API should not be called");
    });

    let error = create_transport_with(Some(client), Some("testChannel"), false)
        .send(&chat_with(
            "testMessage",
            options(
                TelegramOptions::default()
                    .edit(123)
                    .upload_photo(fixture_file()),
            ),
        ))
        .unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
    assert!(
        error
            .message()
            .contains("Editing a message with a locally uploaded media is not supported yet")
    );
}

#[test]
fn testSendWithOptionToAnswerCallbackQuery() {
    let client = callback_client(|_method, url, _options| {
        assert!(url.ends_with("/answerCallbackQuery"), "{url}");

        Returned::Response(json_response(&json(r#"{"ok": true, "result": true}"#), 200))
    });

    let transport = create_transport_with(Some(client), Some("testChannel"), false);
    transport
        .send(&chat_with(
            "testMessage",
            options(TelegramOptions::default().answer_callback_query("123", true, 1)),
        ))
        .unwrap();
}

#[test]
fn testSendWithChannelOverride() {
    let channel_override = "channelOverride";

    let expected_body = json(
        r#"{"chat_id": "channelOverride", "text": "testMessage", "parse_mode": "MarkdownV2"}"#,
    );

    let client = callback_client(move |_method, _url, options| {
        assert_equals_canonicalizing(&expected_body, &json_body(options));

        sent_response()
    });

    let transport = create_transport_with(Some(client), Some("defaultChannel"), false);

    let message_options = TelegramOptions::default().chat_id(channel_override);

    let sent_message = transport
        .send(&chat_with("testMessage", options(message_options)))
        .unwrap()
        .unwrap();

    assert_eq!(Some("1".to_owned()), sent_message.get_message_id());
    assert_eq!(
        "telegram://api.telegram.org?channel=defaultChannel",
        sent_message.get_transport()
    );
}

#[test]
fn testSendWithMarkdownShouldEscapeSpecialCharacters() {
    let expected_body = Value::Array(PhpArray::from_iter([
        ("chat_id", Value::from("testChannel")),
        (
            "text",
            Value::from(
                r"I contain special characters _ * [ ] ( ) ~ ` \> \# \+ \- \= \| \{ \} \. \! \ to send\.",
            ),
        ),
        ("parse_mode", Value::from("MarkdownV2")),
    ]));

    let client = callback_client(move |_method, _url, options| {
        assert_equals_canonicalizing(&expected_body, &json_body(options));

        sent_response()
    });

    let transport = create_transport_with(Some(client), Some("testChannel"), false);

    transport
        .send(&chat(
            r"I contain special characters _ * [ ] ( ) ~ ` > # + - = | { } . ! \ to send.",
        ))
        .unwrap();
}

#[test]
fn testSendWithMarkdownEscapesReservedCharactersButNotMarkup() {
    let cases = [
        (
            "plain text",
            "Hello world. Cost: 10 EUR!",
            r"Hello world\. Cost: 10 EUR\!",
        ),
        (
            "digits and unreserved punctuation",
            "v1.2.3 at 10:30, a/b; x<y",
            r"v1\.2\.3 at 10:30, a/b; x<y",
        ),
        (
            "already escaped",
            r"Version 1\.2 and \\.",
            r"Version 1\.2 and \\\.",
        ),
        (
            "paired markup",
            "*bold* _italic_ __underline__ `code` ~strike~ ||spoiler|| [link](https://symfony.com/)",
            r"*bold* _italic_ __underline__ `code` ~strike~ ||spoiler|| [link](https://symfony\.com/)",
        ),
        (
            "block quotation",
            ">Quote\n>More\n**>Expandable\n>Last line||",
            ">Quote\n>More\n**>Expandable\n>Last line||",
        ),
        (
            "reserved characters outside markup",
            "a > b, a | b, a ! b, **> c",
            r"a \> b, a \| b, a \! b, **\> c",
        ),
        (
            "custom emoji",
            "![\u{1f44d}](tg://emoji?id=5368324170671202286)",
            "![\u{1f44d}](tg://emoji?id\\=5368324170671202286)",
        ),
    ];

    for (case, subject, expected_text) in cases {
        let sent_text = Arc::new(Mutex::new(Value::Null));
        let seen = Arc::clone(&sent_text);
        let client = callback_client(move |_method, _url, options| {
            *seen.lock().unwrap() = get(&json_body(options), "text").clone();

            Returned::Response(json_response(
                &json(r#"{"ok": true, "result": {"message_id": 1}}"#),
                200,
            ))
        });

        create_transport_with(Some(client), Some("testChannel"), false)
            .send(&chat(subject))
            .unwrap();

        assert_eq!(expected_text, text(&sent_text.lock().unwrap()), "{case}");
    }
}

#[rstest]
#[case::photo(TelegramOptions::default().photo("https://localhost/photo.png").has_spoiler(true), "sendPhoto", r#"{"photo": "https://localhost/photo.png", "has_spoiler": true, "chat_id": "testChannel", "parse_mode": "MarkdownV2", "caption": "testMessage"}"#)]
#[case::video(TelegramOptions::default().video("https://localhost/video.mp4"), "sendVideo", r#"{"video": "https://localhost/video.mp4", "chat_id": "testChannel", "parse_mode": "MarkdownV2", "caption": "testMessage"}"#)]
#[case::animation(TelegramOptions::default().animation("https://localhost/animation.gif"), "sendAnimation", r#"{"animation": "https://localhost/animation.gif", "chat_id": "testChannel", "parse_mode": "MarkdownV2", "caption": "testMessage"}"#)]
#[case::audio(TelegramOptions::default().audio("https://localhost/audio.ogg"), "sendAudio", r#"{"audio": "https://localhost/audio.ogg", "chat_id": "testChannel", "parse_mode": "MarkdownV2", "caption": "testMessage"}"#)]
#[case::document(TelegramOptions::default().document("https://localhost/document.odt"), "sendDocument", r#"{"document": "https://localhost/document.odt", "chat_id": "testChannel", "parse_mode": "MarkdownV2", "caption": "testMessage"}"#)]
#[case::sticker(TelegramOptions::default().sticker("https://localhost/sticker.webp", Some("\u{1f916}")), "sendSticker", r#"{"sticker": "https://localhost/sticker.webp", "chat_id": "testChannel", "parse_mode": "MarkdownV2", "emoji": "\ud83e\udd16"}"#)]
#[case::sticker_without_emoji(TelegramOptions::default().sticker("https://localhost/sticker.webp", None), "sendSticker", r#"{"sticker": "https://localhost/sticker.webp", "chat_id": "testChannel", "parse_mode": "MarkdownV2"}"#)]
fn testSendFileByHttpUrlWithOptions(
    #[case] message_options: TelegramOptions,
    #[case] endpoint: &'static str,
    #[case] expected_body: &'static str,
) {
    let client = callback_client(move |_method, url, options| {
        assert!(url.ends_with(endpoint), "{url}");
        assert_equals_canonicalizing(&json(expected_body), &json_body(options));

        sent_response()
    });

    let transport = create_transport_with(Some(client), Some("testChannel"), false);

    assert_sent(
        &transport,
        &chat_with("testMessage", options(message_options)),
    );
}

#[rstest]
#[case::photo(TelegramOptions::default().photo("ABCDEF").has_spoiler(true), "sendPhoto", r#"{"photo": "ABCDEF", "has_spoiler": true, "chat_id": "testChannel", "parse_mode": "MarkdownV2", "caption": "testMessage"}"#)]
#[case::video(TelegramOptions::default().video("ABCDEF"), "sendVideo", r#"{"video": "ABCDEF", "chat_id": "testChannel", "parse_mode": "MarkdownV2", "caption": "testMessage"}"#)]
#[case::animation(TelegramOptions::default().animation("ABCDEF"), "sendAnimation", r#"{"animation": "ABCDEF", "chat_id": "testChannel", "parse_mode": "MarkdownV2", "caption": "testMessage"}"#)]
#[case::audio(TelegramOptions::default().audio("ABCDEF"), "sendAudio", r#"{"audio": "ABCDEF", "chat_id": "testChannel", "parse_mode": "MarkdownV2", "caption": "testMessage"}"#)]
#[case::document(TelegramOptions::default().document("ABCDEF"), "sendDocument", r#"{"document": "ABCDEF", "chat_id": "testChannel", "parse_mode": "MarkdownV2", "caption": "testMessage"}"#)]
fn testSendFileByFileIdWithOptions(
    #[case] message_options: TelegramOptions,
    #[case] endpoint: &'static str,
    #[case] expected_body: &'static str,
) {
    let client = callback_client(move |_method, url, options| {
        assert!(url.ends_with(endpoint), "{url}");
        assert!(json(expected_body).identical(&json_body(options)));

        sent_response()
    });

    let transport = create_transport_with(Some(client), Some("testChannel"), false);

    assert_sent(
        &transport,
        &chat_with("testMessage", options(message_options)),
    );
}

/// The multipart body that a callback body option reads.
fn read_body(options: &PhpArray) -> Vec<u8> {
    let callback = at(options, "body")
        .as_object()
        .and_then(|o| o.downcast_ref::<BodyCallback>())
        .unwrap();
    let mut body = Vec::new();
    loop {
        let chunk = callback.read(16_372).unwrap();
        if chunk.is_empty() {
            break;
        }
        body.extend(chunk);
    }
    body
}

#[rstest]
#[case::photo(TelegramOptions::default().upload_photo(fixture_file()).has_spoiler(true).reply_markup(&ForceReply::new(true, false)), "sendPhoto", "photo", &[("has_spoiler", Param::True), ("reply_markup", Param::Text(r#"{"force_reply":true,"selective":false}"#)), ("chat_id", Param::Text("testChannel")), ("parse_mode", Param::Text("MarkdownV2")), ("photo", Param::File), ("caption", Param::Text("testMessage"))])]
#[case::video(TelegramOptions::default().upload_video(fixture_file()), "sendVideo", "video", &[("chat_id", Param::Text("testChannel")), ("parse_mode", Param::Text("MarkdownV2")), ("video", Param::File), ("caption", Param::Text("testMessage"))])]
#[case::animation(TelegramOptions::default().upload_animation(fixture_file()), "sendAnimation", "animation", &[("chat_id", Param::Text("testChannel")), ("parse_mode", Param::Text("MarkdownV2")), ("animation", Param::File), ("caption", Param::Text("testMessage"))])]
#[case::audio(TelegramOptions::default().upload_audio(fixture_file()), "sendAudio", "audio", &[("chat_id", Param::Text("testChannel")), ("parse_mode", Param::Text("MarkdownV2")), ("audio", Param::File), ("caption", Param::Text("testMessage"))])]
#[case::document(TelegramOptions::default().upload_document(fixture_file()), "sendDocument", "document", &[("chat_id", Param::Text("testChannel")), ("parse_mode", Param::Text("MarkdownV2")), ("document", Param::File), ("caption", Param::Text("testMessage"))])]
#[case::sticker(TelegramOptions::default().upload_sticker(fixture_file(), Some("\u{1f916}")), "sendSticker", "sticker", &[("emoji", Param::Text("\u{1f916}")), ("chat_id", Param::Text("testChannel")), ("parse_mode", Param::Text("MarkdownV2")), ("sticker", Param::File)])]
#[case::sticker_without_emoji(TelegramOptions::default().upload_sticker(fixture_file(), None), "sendSticker", "sticker", &[("chat_id", Param::Text("testChannel")), ("parse_mode", Param::Text("MarkdownV2")), ("sticker", Param::File)])]
fn testSendFileByUploadWithOptions(
    #[case] message_options: TelegramOptions,
    #[case] endpoint: &'static str,
    #[case] file_option: &'static str,
    #[case] expected_parameters: &'static [(&'static str, Param)],
) {
    let client = callback_client(move |_method, url, options| {
        assert!(url.ends_with(endpoint), "{url}");
        let content_type = text(get(
            get(at(options, "normalized_headers"), "content-type"),
            0,
        ));
        let boundary = content_type
            .strip_prefix("Content-Type: multipart/form-data; boundary=")
            .unwrap();

        let mut expected_body = String::new();
        for (key, value) in expected_parameters {
            let value = match value {
                Param::True => "1",
                Param::Text(value) => value,
                Param::File => {
                    assert_eq!(file_option, *key);
                    write!(
                        expected_body,
                        "--{boundary}\nContent-Disposition: form-data; name=\"{key}\"; filename=\"image.png\"\nContent-Type: image/png\n\n%s\n"
                    )
                    .unwrap();
                    continue;
                }
            };
            write!(
                expected_body,
                "--{boundary}\nContent-Disposition: form-data; name=\"{key}\"\n\n{value}\n"
            )
            .unwrap();
        }
        writeln!(expected_body, "--{boundary}--").unwrap();
        let expected_body = expected_body.replace('\n', "\r\n");
        let (before, after) = expected_body.split_once("%s").unwrap();
        let expected_body = [before.as_bytes(), &IMAGE_PNG, after.as_bytes()].concat();

        assert_eq!(expected_body, read_body(options));

        sent_response()
    });

    let transport = create_transport_with(Some(client), Some("testChannel"), false);

    assert_sent(
        &transport,
        &chat_with("testMessage", options(message_options)),
    );
}

/// A value of `$expectedParameters` in `sendFileByUploadProvider`.
#[derive(Debug)]
enum Param {
    /// `true` (sent as `1`).
    True,
    /// A string.
    Text(&'static str),
    /// `self::FIXTURE_FILE` (the uploaded file).
    File,
}

#[test]
fn testSendLocationWithOptions() {
    let expected_body = json(
        r#"{"latitude": 48.8566, "longitude": 2.3522, "chat_id": "testChannel", "parse_mode": "MarkdownV2"}"#,
    );

    let client = callback_client(move |_method, url, options| {
        assert!(url.ends_with("/sendLocation"), "{url}");
        assert_equals_canonicalizing(&expected_body, &json_body(options));

        sent_response()
    });

    let transport = create_transport_with(Some(client), Some("testChannel"), false);

    let message_options = TelegramOptions::default().location(48.8566, 2.3522);

    assert_sent(&transport, &chat_with("", options(message_options)));
}

#[test]
fn testSendVenueWithOptions() {
    let expected_body = json(
        r#"{"latitude": 48.8566, "longitude": 2.3522, "title": "Center of Paris", "address": "France, Paris", "chat_id": "testChannel", "parse_mode": "MarkdownV2"}"#,
    );

    let client = callback_client(move |_method, url, options| {
        assert!(url.ends_with("/sendVenue"), "{url}");
        assert_equals_canonicalizing(&expected_body, &json_body(options));

        sent_response()
    });

    let transport = create_transport_with(Some(client), Some("testChannel"), false);

    let message_options =
        TelegramOptions::default().venue(48.8566, 2.3522, "Center of Paris", "France, Paris");

    assert_sent(&transport, &chat_with("", options(message_options)));
}

#[test]
fn testSendContactWithOptions() {
    let v_card = "BEGIN:VCARD\nVERSION:3.0\nN:Doe;John;;;\nFN:John Doe\nEMAIL;type=INTERNET;type=WORK;type=pref:johnDoe@example.org\nTEL;type=WORK;type=pref:+330186657200\nEND:VCARD";

    let expected_body = Value::Array(PhpArray::from_iter([
        ("phone_number", Value::from("+330186657200")),
        ("first_name", Value::from("John")),
        ("last_name", Value::from("Doe")),
        ("vcard", Value::from(v_card)),
        ("chat_id", Value::from("testChannel")),
        ("parse_mode", Value::from("MarkdownV2")),
    ]));

    let client = callback_client(move |_method, url, options| {
        assert!(url.ends_with("/sendContact"), "{url}");
        assert_equals_canonicalizing(&expected_body, &json_body(options));

        sent_response()
    });

    let transport = create_transport_with(Some(client), Some("testChannel"), false);

    let message_options =
        TelegramOptions::default().contact("+330186657200", "John", Some("Doe"), Some(v_card));

    assert_sent(&transport, &chat_with("", options(message_options)));
}

#[rstest]
#[case::edit_and_answerCallbackQuery(TelegramOptions::default().edit(1).answer_callback_query("", false, 0))]
#[case::edit_and_location(TelegramOptions::default().edit(1).location(48.8566, 2.3522))]
#[case::edit_and_sticker(TelegramOptions::default().edit(1).sticker("", None))]
#[case::edit_and_two_media(TelegramOptions::default().edit(1).photo("").video(""))]
#[case::answerCallbackQuery(TelegramOptions::default().answer_callback_query("", false, 0).video(""))]
#[case::photo(TelegramOptions::default().photo("").video(""))]
#[case::location(TelegramOptions::default().location(48.8566, 2.3522).video(""))]
#[case::audio(TelegramOptions::default().audio("").video(""))]
#[case::document(TelegramOptions::default().document("").video(""))]
#[case::video(TelegramOptions::default().video("").animation(""))]
#[case::animation(TelegramOptions::default().animation("").video(""))]
#[case::venue(TelegramOptions::default().venue(48.8566, 2.3522, "", "").video(""))]
#[case::contact(TelegramOptions::default().contact("", "", None, None).video(""))]
#[case::sticker(TelegramOptions::default().sticker("", None).video(""))]
#[case::uploadPhoto(TelegramOptions::default().upload_photo(fixture_file()).video(""))]
#[case::uploadAudio(TelegramOptions::default().upload_audio(fixture_file()).video(""))]
#[case::uploadDocument(TelegramOptions::default().upload_document(fixture_file()).video(""))]
#[case::uploadVideo(TelegramOptions::default().upload_video(fixture_file()).animation(""))]
#[case::uploadAnimation(TelegramOptions::default().upload_animation(fixture_file()).video(""))]
#[case::uploadSticker(TelegramOptions::default().upload_sticker(fixture_file(), None).video(""))]
fn testUsingMultipleExclusiveOptionsWillProvideExceptions(
    #[case] message_options: TelegramOptions,
) {
    let client = callback_client(|_method, _url, _options| {
        panic!("Telegram API should not be called");
    });
    let transport = create_transport_with(Some(client), Some("testChannel"), false);

    let error = transport
        .send(&chat_with("", options(message_options)))
        .unwrap_err();

    assert!(
        error
            .is_a("Symfony\\Component\\Notifier\\Exception\\MultipleExclusiveOptionsUsedException"),
        "{}: {}",
        error.class_name(),
        error.message()
    );
}

/// `sendFailureProvider()`.
fn failure_client(case: &str) -> SharedHttpClient {
    let http_code = |code: i64| PhpArray::from_iter([("http_code", Value::from(code))]);
    match case {
        "unreachable_server" => Arc::new(MockHttpClient::new(
            ResponseFactory::callback(|_, url, _| {
                let error = format!(
                    "Could not resolve host for \"{}\".",
                    String::from_utf8_lossy(url)
                );
                Ok(Returned::Response(MockResponse::new(
                    "",
                    PhpArray::from_iter([("error", Value::from(error))]),
                )))
            }),
            None,
        )),
        "html_error_page" => responses_client(vec![MockResponse::new(
            "<html>Bad Gateway</html>",
            http_code(502),
        )]),
        "empty_error_body" => responses_client(vec![MockResponse::new("", http_code(502))]),
        "error_body_read_failure" => responses_client(vec![MockResponse::new(
            MockBody::pieces([""]),
            http_code(502),
        )]),
        "html_success_page" => {
            responses_client(vec![MockResponse::new("<html>OK</html>", http_code(200))])
        }
        _ => responses_client(vec![MockResponse::new(
            MockBody::pieces([""]),
            http_code(200),
        )]),
    }
}

#[rstest]
#[case::unreachable_server("unreachable_server")]
#[case::html_error_page("html_error_page")]
#[case::empty_error_body("empty_error_body")]
#[case::error_body_read_failure("error_body_read_failure")]
#[case::html_success_page("html_success_page")]
#[case::success_body_read_failure("success_body_read_failure")]
fn testSendFailureDoesNotExposeCredentials(#[case] case: &str) {
    let transport = TelegramTransport::new(
        "secretToken",
        Some("testChannel"),
        Some(failure_client(case)),
        None,
        false,
    )
    .unwrap();

    let error = transport
        .send(&chat("testMessage"))
        .expect_err("The transport should have thrown.");
    assert!(
        error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"),
        "{}: {}",
        error.class_name(),
        error.message()
    );
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = current {
        assert!(!e.to_string().contains("secretToken"), "{e}");
        current = e.source();
    }
}

/// Sends a message with options to `testChannel`, and gives the requests.
fn send_recorded(subject: &str, telegram_options: Option<TelegramOptions>) -> Arc<Requests> {
    let (client, requests) =
        recording_client(|_, _, _| mock_response(r#"{"ok":true,"result":{"message_id":1}}"#, 200));
    let transport = create_transport_with(Some(client), Some("testChannel"), false);
    let message = match telegram_options {
        Some(telegram_options) => chat_with(subject, options(telegram_options)),
        None => chat(subject),
    };

    assert_sent(&transport, &message);

    requests
}

#[test]
fn testSendLocationOnTheZeroMeridianAndTheEquator() {
    let requests = send_recorded("", Some(TelegramOptions::default().location(0.0, 0.0)));

    assert!(requests.lines()[0].ends_with("/sendLocation"));
    assert_equals_canonicalizing(
        &json(
            r#"{"latitude":0.0,"longitude":0.0,"chat_id":"testChannel","parse_mode":"MarkdownV2"}"#,
        ),
        &json_body(&requests.options()),
    );
}

#[test]
fn testSendVenueOnTheZeroMeridian() {
    let requests = send_recorded(
        "",
        Some(TelegramOptions::default().venue(51.4769, 0.0, "Royal Observatory", "Greenwich")),
    );

    assert!(requests.lines()[0].ends_with("/sendVenue"));
    assert_equals_canonicalizing(
        &json(
            r#"{"latitude":51.4769,"longitude":0.0,"title":"Royal Observatory","address":"Greenwich","chat_id":"testChannel","parse_mode":"MarkdownV2"}"#,
        ),
        &json_body(&requests.options()),
    );
}

#[test]
fn testSendMessageWithZeroAsText() {
    let requests = send_recorded("0", None);

    assert!(requests.lines()[0].ends_with("/sendMessage"));
    assert!(Value::from("0").identical(&requests.json("text")));
}

#[test]
fn testSendPhotoWithZeroAsCaption() {
    let requests = send_recorded(
        "0",
        Some(TelegramOptions::default().photo("https://example.com/photo.png")),
    );

    assert!(requests.lines()[0].ends_with("/sendPhoto"));
    assert!(Value::from("0").identical(&requests.json("caption")));
}

#[test]
fn testSendMessageKeepsZeroAndFalseOptions() {
    let requests = send_recorded(
        "hello",
        Some(
            TelegramOptions::default()
                .message_thread_id(0)
                .disable_notification(false),
        ),
    );

    assert!(Value::Int(0).identical(&requests.json("message_thread_id")));
    assert!(Value::Bool(false).identical(&requests.json("disable_notification")));
}
