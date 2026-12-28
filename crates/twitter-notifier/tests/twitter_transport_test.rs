//! Upstream: symfony/twitter-notifier Tests/TwitterTransportTest.php

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_twitter_notifier::{TwitterOptions, TwitterTransport};
use rstest::rstest;
use symfony_mime::part::File;
use symfony_notifier::message::{ChatMessage, SharedMessage};
use symfony_notifier::test::http::{Returned, callback_client, mock_client, mock_response};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::{at, get, text};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> TwitterTransport {
    TwitterTransport::new(
        "APIK",
        "APIS",
        "TOKEN",
        "SECRET",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("twitter://api.twitter.com", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: TwitterTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: TwitterTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: TwitterTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: TwitterTransport,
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

/// `Tests/fixtures.gif` (185 bytes), in base64: the repository keeps no
/// binary files, so the test writes it to a temporary file.
const FIXTURE_GIF: &str = "R0lGODlhDAAMAIQAAP//9/X17unp5WZmZgAAAOfn515eXvPz7Y6OjuDg4J+fn5OTk6enp56enmlpaWNjY6Ojo4SEhP/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++SH+Dk1hZGUgd2l0aCBHSU1QACwAAAAADAAMAAAFLCAgjoEwnuNAFOhpEMTRiggcz4BNJHrv/zCFcLiwMWYNG84BwwEeECcgggoBADs=";

/// The fixture GIF in a temporary directory of this test (and process),
/// removed when the guard is dropped.
struct FixtureGif(PathBuf);

impl FixtureGif {
    fn new(test: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("twitter-notifier-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fixtures.gif");
        std::fs::write(
            &path,
            php2rs_compatibility_tools::value::base64::decode(FIXTURE_GIF.as_bytes()),
        )
        .unwrap();
        Self(path)
    }

    fn file(&self, filename: Option<&str>) -> File {
        File::new(
            self.0.to_string_lossy().as_bytes(),
            filename.map(str::as_bytes),
        )
    }
}

impl Drop for FixtureGif {
    fn drop(&mut self) {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// One expected request: method, URL and (when given) body; the
/// response body.
type Step = (
    &'static str,
    &'static str,
    Option<&'static str>,
    &'static str,
);

/// A client that checks each request against the next step, as upstream's
/// generator of callbacks does, and that every request is signed.
fn steps_client(steps: &'static [Step]) -> SharedHttpClient {
    let step = AtomicUsize::new(0);
    callback_client(move |method, url, options: &PhpArray| {
        let (expected_method, expected_url, expected_body, body) =
            steps[step.fetch_add(1, Ordering::SeqCst)];
        assert_eq!(expected_method, method);
        assert_eq!(expected_url, url);
        if let Some(expected_body) = expected_body {
            assert_eq!(expected_body, text(at(options, "body")));
        }
        assert!(!get(at(options, "normalized_headers"), "authorization").is_null());

        Returned::Response(mock_response(body, 200))
    })
}

#[test]
fn testBasicTweet() {
    static STEPS: [Step; 1] = [(
        "POST",
        "https://api.twitter.com/2/tweets",
        Some(r#"{"text":"Hello World!"}"#),
        r#"{"data":{"id":"abc123"}}"#,
    )];
    let transport = create_transport(Some(steps_client(&STEPS)));

    let result = transport.send(&chat("Hello World!")).unwrap().unwrap();

    assert_eq!(Some("abc123".to_owned()), result.get_message_id());
}

#[test]
fn testTweetImage() {
    static STEPS: [Step; 6] = [
        (
            "POST",
            "https://upload.twitter.com/1.1/media/upload.json",
            Some("command=INIT&total_bytes=185&media_type=image%2Fgif&media_category=tweet_image"),
            r#"{"media_id_string":"gif123"}"#,
        ),
        (
            "POST",
            "https://upload.twitter.com/1.1/media/upload.json?command=APPEND&media_id=gif123&segment_index=0",
            None,
            "",
        ),
        (
            "POST",
            "https://upload.twitter.com/1.1/media/upload.json?command=FINALIZE&media_id=gif123",
            None,
            r#"{"processing_info":{"state":"pending","check_after_secs": 0}}"#,
        ),
        (
            "GET",
            "https://upload.twitter.com/1.1/media/upload.json?command=STATUS&media_id=gif123",
            None,
            r#"{"processing_info":{"state":"succeeded"}}"#,
        ),
        (
            "POST",
            "https://upload.twitter.com/1.1/media/metadata/create.json",
            Some(r#"{"media_id":"gif123","alt_text":{"text":"A fixture"}}"#),
            r#"{"processing_info":{"state":"succeeded"}}"#,
        ),
        (
            "POST",
            "https://api.twitter.com/2/tweets",
            Some(r#"{"text":"Hello World!","media":{"media_ids":["gif123"]}}"#),
            r#"{"data":{"id":"abc123"}}"#,
        ),
    ];
    let transport = create_transport(Some(steps_client(&STEPS)));

    let fixture = FixtureGif::new("testTweetImage");
    let options = TwitterOptions::default().attach_image(fixture.file(None), "A fixture", &[]);
    let message: SharedMessage =
        Arc::new(ChatMessage::new("Hello World!", Some(Arc::new(options))));
    let result = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("abc123".to_owned()), result.get_message_id());
}

#[test]
fn testTweetVideo() {
    static STEPS: [Step; 8] = [
        (
            "POST",
            "https://upload.twitter.com/1.1/media/upload.json",
            Some("command=INIT&total_bytes=185&media_type=image%2Fgif&media_category=tweet_video"),
            r#"{"media_id_string":"gif123"}"#,
        ),
        (
            "POST",
            "https://upload.twitter.com/1.1/media/upload.json",
            Some("command=INIT&total_bytes=185&media_type=image%2Fgif&media_category=subtitles"),
            r#"{"media_id_string":"sub234"}"#,
        ),
        (
            "POST",
            "https://upload.twitter.com/1.1/media/upload.json?command=APPEND&media_id=gif123&segment_index=0",
            None,
            "",
        ),
        (
            "POST",
            "https://upload.twitter.com/1.1/media/upload.json?command=APPEND&media_id=sub234&segment_index=0",
            None,
            "",
        ),
        (
            "POST",
            "https://upload.twitter.com/1.1/media/upload.json?command=FINALIZE&media_id=gif123",
            None,
            "{}",
        ),
        (
            "POST",
            "https://upload.twitter.com/1.1/media/upload.json?command=FINALIZE&media_id=sub234",
            None,
            "{}",
        ),
        (
            "POST",
            "https://upload.twitter.com/1.1/media/subtitles/create.json",
            Some(
                r#"{"media_id":"gif123","media_category":"tweet_video","subtitle_info":{"subtitles":[{"media_id":"sub234","language_code":"en","display_name":"English"}]}}"#,
            ),
            "",
        ),
        (
            "POST",
            "https://api.twitter.com/2/tweets",
            Some(r#"{"text":"Hello World!","media":{"media_ids":["gif123"]}}"#),
            r#"{"data":{"id":"abc123"}}"#,
        ),
    ];
    let transport = create_transport(Some(steps_client(&STEPS)));

    let fixture = FixtureGif::new("testTweetVideo");
    let options = TwitterOptions::default().attach_video(
        fixture.file(None),
        "",
        Some(fixture.file(Some("English.en.srt"))),
        false,
        &[],
    );
    let message: SharedMessage =
        Arc::new(ChatMessage::new("Hello World!", Some(Arc::new(options))));
    let result = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("abc123".to_owned()), result.get_message_id());
}
