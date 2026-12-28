//! Upstream: symfony/mastodon-notifier Tests/MastodonTransportTest.php

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_mastodon_notifier::{MastodonOptions, MastodonTransport};
use rstest::rstest;
use symfony_mime::part::File;
use symfony_notifier::message::{ChatMessage, SharedMessage};
use symfony_notifier::test::http::{Returned, callback_client, mock_client, mock_response};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::{at, get, text};
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

/// `Tests/fixtures.gif` (a 12x12 GIF), in base64: the repository keeps no
/// binary files, so the test writes it to a temporary file.
const FIXTURE_GIF: &str = "R0lGODlhDAAMAIQAAP//9/X17unp5WZmZgAAAOfn515eXvPz7Y6OjuDg4J+fn5OTk6enp56enmlpaWNjY6Ojo4SEhP/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++SH+Dk1hZGUgd2l0aCBHSU1QACwAAAAADAAMAAAFLCAgjoEwnuNAFOhpEMTRiggcz4BNJHrv/zCFcLiwMWYNG84BwwEeECcgggoBADs=";

fn create_transport(client: Option<SharedHttpClient>) -> MastodonTransport {
    let transport = MastodonTransport::new(
        "testAccessToken",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

/// `$this->assertArrayHasKey('authorization', $options['normalized_headers'])`.
fn assert_authorization(options: &php2rs_compatibility_tools::value::PhpArray) {
    assert!(!get(at(options, "normalized_headers"), "authorization").is_null());
}

#[rstest]
#[case::d0("mastodon://host.test", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: MastodonTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello World!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: MastodonTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello World!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: MastodonTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello World!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: MastodonTransport,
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

#[test]
fn testBasicStatus() {
    let transport = create_transport(Some(callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://host.test/api/v1/statuses", url);
        assert_eq!(r#"{"status":"Hello World!"}"#, text(at(options, "body")));
        assert_authorization(options);

        Returned::Response(mock_response(r#"{"id":"103254962155278888"}"#, 200))
    })));

    let result = transport.send(&chat("Hello World!")).unwrap().unwrap();

    assert_eq!(
        Some("103254962155278888".to_owned()),
        result.get_message_id()
    );
}

#[test]
fn testStatusWithPoll() {
    let transport = create_transport(Some(callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://host.test/api/v1/statuses", url);
        assert_eq!(
            r#"{"poll":{"options":["choice1","choice2"],"expires_in":3600},"status":"Hello World!"}"#,
            text(at(options, "body"))
        );
        assert_authorization(options);

        Returned::Response(mock_response(r#"{"id":"103254962155278888"}"#, 200))
    })));

    let options = MastodonOptions::default().poll(&["choice1", "choice2"], 3600);
    let message: SharedMessage =
        Arc::new(ChatMessage::new("Hello World!", Some(Arc::new(options))));
    let result = transport.send(&message).unwrap().unwrap();

    assert_eq!(
        Some("103254962155278888".to_owned()),
        result.get_message_id()
    );
}

/// The fixture GIF in a temporary directory of this test (and process),
/// removed when the guard is dropped.
struct FixtureGif(PathBuf);

impl FixtureGif {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "mastodon-notifier-testStatusWithMedia-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fixtures.gif");
        std::fs::write(
            &path,
            php2rs_compatibility_tools::value::base64::decode(FIXTURE_GIF.as_bytes()),
        )
        .unwrap();
        Self(path)
    }
}

impl Drop for FixtureGif {
    fn drop(&mut self) {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[test]
fn testStatusWithMedia() {
    let step = AtomicUsize::new(0);
    let transport = create_transport(Some(callback_client(move |method, url, options| {
        assert_eq!("POST", method);
        if 0 == step.fetch_add(1, Ordering::SeqCst) {
            assert_eq!("https://host.test/api/v2/media", url);
            assert_authorization(options);

            Returned::Response(mock_response(r#"{"id":"256"}"#, 200))
        } else {
            assert_eq!("https://host.test/api/v1/statuses", url);
            assert_eq!(
                r#"{"status":"Hello World!","media_ids":["256"]}"#,
                text(at(options, "body"))
            );
            assert_authorization(options);

            Returned::Response(mock_response(r#"{"id":"103254962155278888"}"#, 200))
        }
    })));

    let fixture = FixtureGif::new();
    let gif = fixture.0.to_string_lossy().into_owned();
    let options = MastodonOptions::default().attach_media(
        File::new(&gif, None),
        Some(File::new(&gif, None)),
        Some("A fixture"),
        Some("1.0,0.75"),
    );
    let message: SharedMessage =
        Arc::new(ChatMessage::new("Hello World!", Some(Arc::new(options))));
    let result = transport.send(&message).unwrap().unwrap();

    assert_eq!(
        Some("103254962155278888".to_owned()),
        result.get_message_id()
    );
}
