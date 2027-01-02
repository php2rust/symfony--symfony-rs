//! Upstream: symfony/mastodon-notifier Tests/MastodonTransportTest.php

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mastodon_notifier::{MastodonOptions, MastodonTransport};
use rstest::rstest;
use symfony_http_client::callback::Callback;
use symfony_http_client::{MockResponse, Response};
use symfony_mime::part::File;
use symfony_notifier::message::{ChatMessage, SharedMessage};
use symfony_notifier::test::http::{
    Returned, assert_transport_exception, callback_client, mock_client, mock_response,
    recording_client, responses_client,
};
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
    fn new(test: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("mastodon-notifier-{test}-{}", std::process::id()));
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

    let fixture = FixtureGif::new("testStatusWithMedia");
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

/// A message with the fixture as its media.
fn media_message(fixture: &FixtureGif) -> SharedMessage {
    let gif = fixture.0.to_string_lossy().into_owned();
    let options = MastodonOptions::default().attach_media(File::new(&gif, None), None, None, None);
    Arc::new(ChatMessage::new("Hello World!", Some(Arc::new(options))))
}

/// `new MockResponse($body, ['http_code' => $code, 'pause_handler' =>
/// $pause])`; the handler keeps the delays.
fn pausing_response(body: &str, http_code: i64, pauses: &Arc<Mutex<Vec<f64>>>) -> Response {
    let pauses = Arc::clone(pauses);
    let pause_handler = Callback::object(move |arguments| {
        if let Some(Value::Float(delay)) = arguments.first() {
            pauses.lock().unwrap().push(*delay);
        }
        Ok(Value::Null)
    });
    MockResponse::new(
        body.to_owned(),
        PhpArray::from_iter([
            ("http_code", Value::Int(http_code)),
            ("pause_handler", pause_handler),
        ]),
    )
}

#[test]
fn testStatusWaitsForMediaProcessing() {
    let pauses = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&pauses);
    let step = AtomicUsize::new(0);
    let (client, requests) = recording_client(move |_, _, options| {
        let step = step.fetch_add(1, Ordering::SeqCst);
        match step {
            0 => mock_response(r#"{"id":"256"}"#, 202),
            1 | 2 => {
                assert_authorization(options);
                pausing_response(r#"{"id":"256"}"#, if 1 == step { 206 } else { 200 }, &seen)
            }
            _ => mock_response(r#"{"id":"123"}"#, 200),
        }
    });
    let fixture = FixtureGif::new("testStatusWaitsForMediaProcessing");

    let result = create_transport(Some(client))
        .send(&media_message(&fixture))
        .unwrap()
        .unwrap();

    assert_eq!(
        vec![
            "POST https://host.test/api/v2/media",
            "GET https://host.test/api/v1/media/256",
            "GET https://host.test/api/v1/media/256",
            "POST https://host.test/api/v1/statuses",
        ],
        requests.lines()
    );
    assert_eq!(
        r#"{"status":"Hello World!","media_ids":["256"]}"#,
        requests.body()
    );
    assert_eq!(Some("123".to_owned()), result.get_message_id());
    assert_eq!(vec![1.0, 2.0], *pauses.lock().unwrap());
}

#[test]
fn testMediaProcessingFails() {
    let pauses = Arc::default();
    let (client, _requests) = recording_client(move |method, _, _| {
        if "GET" == method {
            pausing_response(r#"{"error":"Processing failed"}"#, 422, &pauses)
        } else {
            mock_response(r#"{"id":"256"}"#, 202)
        }
    });
    let fixture = FixtureGif::new("testMediaProcessingFails");

    assert_transport_exception(
        "Processing failed",
        &create_transport(Some(client)),
        &media_message(&fixture),
    );
}

#[test]
fn testMediaProcessingTimesOut() {
    let pauses = Arc::default();
    let (client, requests) = recording_client(move |method, _, _| {
        if "GET" == method {
            pausing_response(r#"{"id":"256"}"#, 206, &pauses)
        } else {
            mock_response(r#"{"id":"256"}"#, 202)
        }
    });
    let fixture = FixtureGif::new("testMediaProcessingTimesOut");

    assert_transport_exception(
        "still processing",
        &create_transport(Some(client)),
        &media_message(&fixture),
    );
    assert_eq!(61, requests.count());
}

#[rstest]
#[case::url(r#""https://host.test/media/a.png""#)]
#[case::null("null")]
fn testStatusIsPostedWhenMediaCannotBeRead(#[case] media_url: &'static str) {
    let pauses = Arc::default();
    let (client, _requests) = recording_client(move |method, url, _| {
        if "GET" == method {
            return pausing_response(
                r#"{"error":"Insufficient permissions: read:media."}"#,
                403,
                &pauses,
            );
        }
        if url.ends_with("/media") {
            mock_response(&format!(r#"{{"id":"256","url":{media_url}}}"#), 202)
        } else {
            mock_response(r#"{"id":"123"}"#, 200)
        }
    });
    let fixture = FixtureGif::new(&format!(
        "testStatusIsPostedWhenMediaCannotBeRead-{}",
        media_url.len()
    ));

    let result = create_transport(Some(client))
        .send(&media_message(&fixture))
        .unwrap()
        .unwrap();

    assert_eq!(Some("123".to_owned()), result.get_message_id());
}

#[rstest]
#[case::error(
    r#"{"error":"The access token is invalid"}"#,
    "Unable to post the Mastodon message: \"The access token is invalid\"."
)]
#[case::error_and_description(
    r#"{"error":"invalid_token","error_description":"The access token is invalid"}"#,
    "Unable to post the Mastodon message: \"The access token is invalid\" (invalid_token)."
)]
#[case::no_error(
    r#"{"message":"Unauthenticated."}"#,
    "Unable to post the Mastodon message: \"{\"message\":\"Unauthenticated.\"}\"."
)]
fn testStatusWithErrorResponseThrows(#[case] body: &str, #[case] expected_message: &str) {
    let client = responses_client(vec![mock_response(body, 401)]);

    assert_transport_exception(
        expected_message,
        &create_transport(Some(client)),
        &chat("Hello World!"),
    );
}

#[test]
fn testMediaUploadWithErrorResponseThrows() {
    let client = responses_client(vec![mock_response(
        r#"{"error":"Validation failed: File content type is invalid"}"#,
        422,
    )]);
    let fixture = FixtureGif::new("testMediaUploadWithErrorResponseThrows");

    assert_transport_exception(
        "Unable to upload media as attachment: \"Validation failed: File content type is invalid\".",
        &create_transport(Some(client)),
        &media_message(&fixture),
    );
}
