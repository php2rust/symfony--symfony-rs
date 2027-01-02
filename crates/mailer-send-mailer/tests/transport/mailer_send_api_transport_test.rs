//! Port of Symfony\Component\Mailer\Bridge\MailerSend\Tests\Transport\MailerSendApiTransportTest.php.
//!
//! Upstream: symfony/mailer-send-mailer Tests/Transport/MailerSendApiTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, base64};
use php2rs_rustfony_mailer_send_mailer::transport::MailerSendApiTransport;
use rstest::rstest;
use symfony_http_client::mock_http_client::{ResponseFactory, Returned};
use symfony_http_client::response::MockResponse;
use symfony_http_client::{HttpClientInterface as _, MockHttpClient};
use symfony_mailer::test::api::{
    array, assert_error_without_message, assert_inline_content_id, assert_json, at,
    callback_client, envelope, exchange, get, has_key, json_body, json_response, mail as api_mail,
    path, string_of, template_email, tracked_email, zero_bodies,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

use super::{TOO_MANY_TAGS, tagged_email};

const HTTP_TRANSPORT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\HttpTransportException";

fn transport(client: Option<SharedHttpClient>) -> MailerSendApiTransport {
    MailerSendApiTransport::new("ACCESS_KEY", client, None, None).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

/// `new MockResponse('', ['http_code' => 202, 'response_headers' =>
/// ['x-message-id' => 'test_message_id']])`.
fn accepted() -> Returned {
    let mut headers = PhpArray::new();
    headers.insert("x-message-id", Value::from("test_message_id"));
    let mut info = PhpArray::new();
    info.insert("http_code", Value::from(202));
    info.insert("response_headers", Value::Array(headers));
    Returned::from(MockResponse::new("", info))
}

/// The test mail: subject, to and from.
fn mail() -> Email {
    let mut mail = Email::new(None, None);
    mail.subject("Test subject").expect("subject");
    mail.to([address("test_to@example.com", "Test to name")])
        .expect("to");
    mail.from([address("test_from@example.com", "Test from name")])
        .expect("from");
    mail
}

/// `mail()` with a cc, a bcc and a reply-to.
fn mail_with_copies() -> Email {
    let mut mail = mail();
    mail.add_cc(["test_cc@example.com"]).expect("cc");
    mail.add_bcc(["test_bcc@example.com"]).expect("bcc");
    mail.add_reply_to(["test_reply_to@example.com"])
        .expect("reply-to");
    mail
}

fn send(transport: &MailerSendApiTransport, mail: Email) -> String {
    transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message")
        .get_message_id()
        .to_owned()
}

/// The `HttpTransportException` message of a failed send.
fn send_error(client: SharedHttpClient) -> String {
    let mut mail = mail();
    mail.text(Some(Body::from("Lorem ipsum.")), "utf-8")
        .expect("text");
    let error = transport(Some(client))
        .send(&SharedMessage::new(mail), None)
        .expect_err("an HttpTransportException");
    assert!(error.is_a(HTTP_TRANSPORT_EXCEPTION));
    error.message().to_string()
}

#[rstest]
#[case::default(transport(None), "mailersend+api://api.mailersend.com")]
#[case::host(transport(None).set_host(Some("example.com")), "mailersend+api://example.com")]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "mailersend+api://example.com:99"
)]
fn testToString(#[case] transport: MailerSendApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSendBasicEmail() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.mailersend.com/v1/email", url);

        let body = json_body(options);
        assert_eq!(
            "test_from@example.com",
            string_of(get(at(&body, "from"), "email"))
        );
        assert_eq!("Test from name", string_of(get(at(&body, "from"), "name")));
        assert_eq!(
            "test_to@example.com",
            string_of(get(get(at(&body, "to"), 0), "email"))
        );
        assert_eq!(
            "Test to name",
            string_of(get(get(at(&body, "to"), 0), "name"))
        );
        assert_eq!("Test subject", string_of(at(&body, "subject")));
        assert_eq!("Lorem ipsum.", string_of(at(&body, "text")));
        assert_eq!(
            "<html><body><p>Lorem ipsum.</p></body></html>",
            string_of(at(&body, "html"))
        );

        accepted()
    });

    let mut mail = mail_with_copies();
    mail.text(Some(Body::from("Lorem ipsum.")), "utf-8")
        .expect("text");
    mail.html(
        Some(Body::from("<html><body><p>Lorem ipsum.</p></body></html>")),
        "utf-8",
    )
    .expect("html");

    assert_eq!("test_message_id", send(&transport(Some(client)), mail));
}

#[test]
fn testSendEmailWithAttachment() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.mailersend.com/v1/email", url);

        let body = json_body(options);
        let attachment =
            |index: i64, key: &str| string_of(get(get(at(&body, "attachments"), index), key));

        assert_eq!(
            b"content".to_vec(),
            base64::decode(attachment(0, "content").as_bytes())
        );
        assert_eq!("attachment.txt", attachment(0, "filename"));
        assert_eq!(
            b"inline content".to_vec(),
            base64::decode(attachment(1, "content").as_bytes())
        );
        assert_eq!("inline.txt", attachment(1, "filename"));
        assert_eq!("inline", attachment(1, "disposition"));
        assert_eq!("test_cid@symfony", attachment(1, "id"));

        accepted()
    });

    let mut mail = mail_with_copies();
    mail.html(
        Some(Body::from(
            "<html><body><p>Lorem ipsum.</p><img src=\"cid:test_cid@symfony\"></body></html>",
        )),
        "utf-8",
    )
    .expect("html");
    mail.add_part(
        DataPart::new("content", Some(b"attachment.txt"), Some("text/plain"), None).expect("part"),
    );
    let mut inline = DataPart::new(
        "inline content",
        Some(b"inline.txt"),
        Some("text/plain"),
        None,
    )
    .expect("part");
    inline.as_inline();
    inline.set_content_id("test_cid@symfony").expect("cid");
    mail.add_part(inline);

    assert_eq!("test_message_id", send(&transport(Some(client)), mail));
}

#[test]
fn testSendThrowsForErrorResponse() {
    let client = callback_client(|_, _, _| {
        let mut body = PhpArray::new();
        body.insert("message", Value::from("i'm a teapot"));
        json_response(&Value::Array(body), 418)
    });

    assert!(send_error(client).contains("Unable to send an email: i'm a teapot (code 418)."));
}

#[test]
fn testSendThrowsForAllSuppressed() {
    let client = callback_client(|_, _, _| {
        let mut warning = PhpArray::new();
        warning.insert("type", Value::from("ALL_SUPPRESSED"));
        let mut body = PhpArray::new();
        body.insert(
            "message",
            Value::from("There are some warnings for your request."),
        );
        body.insert(
            "warnings",
            Value::Array(PhpArray::list([Value::Array(warning)])),
        );
        json_response(&Value::Array(body), 202)
    });

    assert!(
        send_error(client)
            .contains("Unable to send an email: There are some warnings for your request.")
    );
}

#[test]
fn testSendThrowsForBadResponse() {
    let client = callback_client(|_, _, _| {
        let mut info = PhpArray::new();
        info.insert("http_code", Value::from(202));
        Returned::from(MockResponse::new("test", info))
    });

    assert!(send_error(client).contains("Unable to send an email: \"test\" (code 202)."));
}

/// `getPayload()` with an envelope from alice to bob, through
/// `ReflectionMethod`.
fn payload(email: &Email) -> symfony_mailer::exception::Result<Value> {
    MailerSendApiTransport::get_payload(email, &envelope("alice@system.com", &["bob@system.com"]))
        .map(Value::Array)
}

#[test]
fn testRemoteTemplate() {
    let payload =
        payload(&template_email("tpl_123", r#"{"firstName": "Fabien"}"#)).expect("payload");

    assert_eq!(&Value::from("tpl_123"), get(&payload, "template_id"));
    assert_eq!(
        &array(r#"[{"email": "bob@system.com", "data": {"firstName": "Fabien"}}]"#),
        get(&payload, "personalization")
    );
    for key in ["subject", "text", "html"] {
        assert!(!has_key(&payload, key));
    }
}

#[test]
fn testRemoteTemplateWithSubject() {
    let mut email = template_email("tpl_123", "[]");
    email.subject("Hello!").expect("subject");

    let payload = payload(&email).expect("payload");

    assert_eq!(&Value::from("Hello!"), get(&payload, "subject"));
    assert_eq!(&Value::from("tpl_123"), get(&payload, "template_id"));
    assert!(!has_key(&payload, "personalization"));
}

#[test]
fn testTrackingHeader() {
    for flag in [true, false] {
        let payload = payload(&tracked_email(Some(flag), Some(flag))).expect("payload");

        assert_eq!(&Value::Bool(flag), path(&payload, "settings.track_opens"));
        assert_eq!(&Value::Bool(flag), path(&payload, "settings.track_clicks"));
    }
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    let payload = payload(&tracked_email(None, Some(false))).expect("payload");

    assert!(!has_key(get(&payload, "settings"), "track_opens"));
    assert_eq!(&Value::Bool(false), path(&payload, "settings.track_clicks"));
}

#[test]
fn testTagHeaders() {
    let payload = payload(&tagged_email(&["tag1", "tag2"])).expect("payload");

    assert_eq!(&array(r#"["tag1", "tag2"]"#), get(&payload, "tags"));
}

#[test]
fn testPayloadHasNoTagsWithoutTagHeader() {
    let payload = payload(&Email::new(None, None)).expect("payload");

    assert!(!has_key(&payload, "tags"));
}

#[test]
fn testTagHeadersThrowsForTooManyTags() {
    let error = payload(&tagged_email(&[
        "tag0", "tag1", "tag2", "tag3", "tag4", "tag5",
    ]))
    .expect_err("a TransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert_eq!(TOO_MANY_TAGS, error.message());
}

#[test]
fn testAcceptedEmailWithUnbufferedWarnings() {
    let factory = ResponseFactory::callback(|_, _, _| {
        let mut headers = PhpArray::new();
        headers.insert("x-message-id", Value::from("test_message_id"));
        let mut info = PhpArray::new();
        info.insert("http_code", Value::from(202));
        info.insert("response_headers", Value::Array(headers));
        Ok(Returned::from(MockResponse::new(
            r#"{"warnings":[{"type":"SOME_SUPPRESSED"}]}"#,
            info,
        )))
    });
    let mut options = PhpArray::new();
    options.insert("buffer", Value::Bool(false));
    let client = MockHttpClient::new(factory, None)
        .with_options(options)
        .expect("options");
    let mut email = api_mail("foo@example.com", &["a@example.com", "b@example.com"]);
    email
        .text(Some(Body::from("Hello")), "utf-8")
        .expect("text");

    let sent = transport(Some(Arc::new(client)))
        .send(&SharedMessage::new(email), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("test_message_id", sent.get_message_id());
}

#[test]
fn testSendThrowsWhenAllSuppressedWithoutMessage() {
    let mut email = mail();
    email
        .text(Some(Body::from("Lorem ipsum.")), "utf-8")
        .expect("text");

    let error = exchange(
        |client| transport(Some(client)),
        email,
        None,
        (r#"{"warnings":[{"type":"ALL_SUPPRESSED"}]}"#, 202),
    )
    .sent
    .expect_err("an HttpTransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert!(
        error
            .message()
            .contains("Unable to send an email: All suppressed")
    );
}

#[rstest]
#[case::word(Some("logo"), Some("logo"))]
#[case::file_name(Some("my-logo.min-2.png"), Some("my-logo.min-2.png"))]
#[case::name_with_an_at_sign(Some("logo@2x-dark.min-2.png"), Some("logo@2x-dark.min-2.png"))]
#[case::no_name(None, None)]
#[case::name_with_a_space(Some("my logo.png"), None)]
#[case::name_with_a_trailing_line_feed(Some("logo.png\n"), None)]
#[case::name_with_consecutive_dots(Some("logo..png"), None)]
fn testInlineAttachmentWithoutContentId(
    #[case] name: Option<&str>,
    #[case] expected: Option<&str>,
) {
    assert_inline_content_id(
        |client| transport(Some(client)),
        |body| string_of(path(body, "attachments.0.id")),
        name,
        expected,
    );
}

#[test]
fn testSendThrowsForErrorResponseWithoutMessage() {
    assert_error_without_message(
        |client| transport(Some(client)),
        r#"Unable to send an email: {"error":"Internal Server Error"} (code 500)."#,
    );
}

#[test]
fn testBodiesEqualToZero() {
    let body = exchange(
        |client| transport(Some(client)),
        zero_bodies(),
        None,
        ("{}", 200),
    )
    .body;

    assert_eq!("0", string_of(path(&body, "text")));
    assert_eq!("0", string_of(path(&body, "html")));
}

#[test]
fn testSenderNameEqualToZero() {
    let mut email = api_mail("foo@example.com", &["bar@example.com"]);
    email
        .text(Some(Body::from("Hello")), "utf-8")
        .expect("text");
    let envelope = Envelope::new(
        address("foo@example.com", "0"),
        vec![address("bar@example.com", "")],
    )
    .expect("an envelope");

    let body = exchange(
        |client| transport(Some(client)),
        email,
        Some(&EnvelopeRef::new(envelope)),
        ("{}", 202),
    )
    .body;

    assert_json(
        r#"{"email":"foo@example.com","name":"0"}"#,
        path(&body, "from"),
    );
}
