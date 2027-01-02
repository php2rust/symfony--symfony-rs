//! Port of Symfony\Component\Mailer\Bridge\MicrosoftGraph\Tests\Transport\MicrosoftGraphApiTransportTest.php.
//!
//! Upstream: symfony/microsoft-graph-mailer Tests/Transport/MicrosoftGraphApiTransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, base64, json};
use php2rs_rustfony_microsoft_graph_mailer::transport::MicrosoftGraphApiTransport;
use rstest::rstest;
use symfony_http_client::MockResponse;
use symfony_http_client::mock_http_client::Returned;
use symfony_mailer::test::api::{
    assert_inline_content_id, assert_json, at, callback_client, exchange, get, json_body, path,
    string_of, zero_bodies, zero_names,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::email::{
    PRIORITY_HIGH, PRIORITY_HIGHEST, PRIORITY_LOW, PRIORITY_LOWEST, PRIORITY_NORMAL,
};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

use crate::token_manager_mock::TokenManagerMock;

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

/// `new MicrosoftGraphApiTransport($graph, new TokenManagerMock(),
/// $noSave, $client)`.
fn transport(
    graph: &str,
    no_save: bool,
    client: Option<SharedHttpClient>,
) -> MicrosoftGraphApiTransport {
    MicrosoftGraphApiTransport::new(
        graph,
        TokenManagerMock::shared(),
        no_save,
        client,
        None,
        None,
    )
    .expect("transport")
}

/// `new MockResponse('', ['http_code' => $code])`.
fn empty_response(code: i64) -> Returned {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::from(code));
    Returned::from(MockResponse::new("", info))
}

/// A client that checks the request to `graph` for `fabpot@symfony.com`
/// and gives `check` the request's `message`.
fn client(check: impl Fn(&Value) + Send + Sync + 'static) -> SharedHttpClient {
    callback_client(move |method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://graph/v1.0/users/fabpot@symfony.com/sendMail", url);
        check(at(&json_body(options), "message"));
        empty_response(202)
    })
}

/// The mail from Fabien to Bob with the subject `Hello!`.
fn mail() -> Email {
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("bob@symfony.com", "Bob")]).expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail
}

/// [`mail()`] with the text `Hello There!`.
fn text_mail() -> Email {
    let mut mail = mail();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    mail
}

fn send(transport: &MicrosoftGraphApiTransport, mail: Email) {
    transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent");
}

fn has_key(value: &Value, key: &str) -> bool {
    matches!(value, Value::Array(array) if array.contains_key(&Key::from(key)))
}

fn len(value: &Value) -> usize {
    match value {
        Value::Array(array) => array.len(),
        _ => 0,
    }
}

/// `$value['emailAddress'][$key]`.
fn email_address<'a>(value: &'a Value, key: &str) -> &'a Value {
    get(get(value, "emailAddress"), key)
}

#[rstest]
#[case::graph(
    transport("graph.ms.com", false, None),
    "microsoftgraph+api://graph.ms.com"
)]
fn testToString(#[case] transport: MicrosoftGraphApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://graph/v1.0/users/fabpot@symfony.com/sendMail", url);

        let authorization = get(at(options, "normalized_headers"), "authorization");
        assert!(len(authorization) > 0);

        let body = json_body(options);
        let message = at(&body, "message");

        assert_eq!(
            &Value::from("Fabien"),
            email_address(get(message, "sender"), "name")
        );
        assert_eq!(
            &Value::from("fabpot@symfony.com"),
            email_address(get(message, "sender"), "address")
        );

        assert_eq!(&Value::from("Hello!"), get(message, "subject"));

        let mail_body = get(message, "body");
        assert_eq!(&Value::from("Hello There!"), get(mail_body, "content"));
        assert_eq!(&Value::from("text"), get(mail_body, "contentType"));

        assert_eq!(&Value::from("normal"), get(message, "importance"));

        let to = get(message, "toRecipients");
        assert_eq!(1, len(to));
        assert_eq!(&Value::from("Bob"), email_address(get(to, 0), "name"));
        assert_eq!(
            &Value::from("bob@symfony.com"),
            email_address(get(to, 0), "address")
        );

        let reply_to = get(message, "replyTo");
        assert_eq!(1, len(reply_to));
        assert!(!has_key(get(get(reply_to, 0), "emailAddress"), "name"));
        assert_eq!(
            &Value::from("bob@symfony.com"),
            email_address(get(reply_to, 0), "address")
        );

        let attachment = get(get(message, "attachments"), 0);
        assert_eq!(
            &Value::from("#microsoft.graph.fileAttachment"),
            get(attachment, "@odata.type")
        );
        assert_eq!(&Value::from("Hello There!"), get(attachment, "name"));
        assert_eq!(
            &Value::from(base64::encode(b"content")),
            get(attachment, "contentBytes")
        );
        assert_eq!(&Value::from("text/plain"), get(attachment, "contentType"));
        assert!(!has_key(attachment, "contentId"));
        assert!(!has_key(attachment, "isInline"));

        empty_response(202)
    });

    let mut mail = text_mail();
    mail.reply_to(["bob@symfony.com"]).expect("reply to");
    mail.attach("content", Some(b"Hello There!"), Some("text/plain"))
        .expect("attach");

    send(&transport("graph", false, Some(client)), mail);
}

#[test]
fn testCcBcc() {
    let client = client(|message| {
        let cc = get(message, "ccRecipients");
        assert_eq!(1, len(cc));
        assert_eq!(&Value::from("Alice"), email_address(get(cc, 0), "name"));
        assert_eq!(
            &Value::from("alice-cc@symfony.com"),
            email_address(get(cc, 0), "address")
        );

        let bcc = get(message, "bccRecipients");
        assert_eq!(1, len(bcc));
        assert_eq!(&Value::from("Alice"), email_address(get(bcc, 0), "name"));
        assert_eq!(
            &Value::from("alice-bcc@symfony.com"),
            email_address(get(bcc, 0), "address")
        );
    });

    let mut mail = mail();
    mail.cc([address("alice-cc@symfony.com", "Alice")])
        .expect("cc");
    mail.bcc([address("alice-bcc@symfony.com", "Alice")])
        .expect("bcc");
    mail.text(Some(Body::from("Hello world")), "utf-8")
        .expect("text");

    send(&transport("graph", false, Some(client)), mail);
}

#[test]
fn testEnvelopeRecipientsAreUsedInsteadOfToHeader() {
    let client = callback_client(|_, _, options| {
        let body = json_body(options);
        let to = get(at(&body, "message"), "toRecipients");

        assert_eq!(1, len(to));
        assert_eq!(
            &Value::from("override@symfony.com"),
            email_address(get(to, 0), "address")
        );

        empty_response(202)
    });

    let envelope = EnvelopeRef::new(
        Envelope::new(
            address("fabpot@symfony.com", ""),
            vec![address("override@symfony.com", "")],
        )
        .expect("envelope"),
    );
    transport("graph", false, Some(client))
        .send(&SharedMessage::new(text_mail()), Some(&envelope))
        .expect("sent");
}

#[test]
fn testHtmlBody() {
    let client = client(|message| {
        let mail_body = get(message, "body");
        assert_eq!(
            &Value::from("<html>Hello There!</html>"),
            get(mail_body, "content")
        );
        assert_eq!(&Value::from("html"), get(mail_body, "contentType"));
    });

    let mut mail = mail();
    mail.html(Some(Body::from("<html>Hello There!</html>")), "utf-8")
        .expect("html");

    send(&transport("graph", false, Some(client)), mail);
}

#[test]
fn testEmbeddedAttachment() {
    let client = client(|message| {
        let attachment = get(get(message, "attachments"), 0);
        assert_eq!(&Value::from("Embedded content"), get(attachment, "name"));
        assert_eq!(
            &Value::from("Y29udGVudA=="),
            get(attachment, "contentBytes")
        );
        // /^[0-9a-f]{32}@symfony$/
        let Value::String(content_id) = get(attachment, "contentId") else {
            panic!("a content id");
        };
        let content_id = content_id.to_string_lossy();
        let hex = content_id.strip_suffix("@symfony").expect("@symfony");
        assert_eq!(32, hex.len());
        assert!(hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
        assert_eq!(&Value::Bool(true), get(attachment, "isInline"));
    });

    let mut mail = mail();
    mail.embed("content", Some(b"Embedded content"), Some("text/plain"))
        .expect("embed");

    send(&transport("graph", false, Some(client)), mail);
}

#[test]
fn testRespectsNoSaveParameter() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://graph/v1.0/users/fabpot@symfony.com/sendMail", url);

        let body = json_body(options);

        assert_eq!(&Value::Bool(false), at(&body, "saveToSentItems"));

        empty_response(202)
    });

    send(&transport("graph", true, Some(client)), text_mail());
}

#[test]
fn testCustomHeader() {
    let client = client(|message| {
        let headers = get(message, "internetMessageHeaders");
        assert_eq!(1, len(headers));
        assert_eq!(&Value::from("X-Something"), get(get(headers, 0), "name"));
        assert_eq!(&Value::from("HeaderValue"), get(get(headers, 0), "value"));
    });

    let mut mail = text_mail();
    mail.get_headers_mut()
        .add_header("X-Something", "HeaderValue")
        .expect("header");

    send(&transport("graph", true, Some(client)), mail);
}

#[rstest]
#[case::x_ms_client_request_id("x-ms-client-request-id", "id")]
#[case::operation_id("operation-id", "operation-id")]
#[case::authorization("authorization", "auth")]
#[case::x_ms_content_sha256("x-ms-content-sha256", "hash")]
#[case::received("received", "from localhost")]
#[case::dkim_signature("dkim-signature", "signature")]
#[case::content_transfer_encoding("content-transfer-encoding", "quoted-printable")]
#[case::sender("sender", "hugo@example.com")]
#[case::cc("cc", "alice@example.com")]
#[case::bcc("bcc", "bob@example.com")]
#[case::content_type("content-type", "text/plain")]
#[case::reply_to("reply-to", "fabpot@symfony.com")]
#[case::return_path("Return-Path", "fabpot@symfony.com")]
#[case::content_language("Content-Language", "en-US")]
#[case::in_reply_to("In-Reply-To", "<abc@symfony.com>")]
#[case::references("References", "<abc@symfony.com>")]
#[case::auto_submitted("Auto-Submitted", "auto-generated")]
fn testHeadersToBypass(#[case] header: &str, #[case] value: &str) {
    let client = callback_client(|_, _, options| {
        let body = json_body(options);

        assert!(get(at(&body, "message"), "internetMessageHeaders").is_null());

        empty_response(202)
    });

    let mut mail = text_mail();
    mail.get_headers_mut()
        .add_header(header, value)
        .expect("header");

    send(&transport("graph", true, Some(client)), mail);
}

#[test]
fn testOnlyXPrefixedHeadersAreForwarded() {
    let client = callback_client(|_, _, options| {
        let body = json_body(options);
        let expected = json::decode_assoc(
            br#"[{"name": "X-Something", "value": "HeaderValue"}]"#,
            512,
            false,
        )
        .expect("JSON");

        assert!(expected.identical(get(at(&body, "message"), "internetMessageHeaders")));

        empty_response(202)
    });

    let mut mail = text_mail();
    let headers = mail.get_headers_mut();
    headers
        .add_header("Content-Language", "en-US")
        .expect("header");
    headers
        .add_header("X-Something", "HeaderValue")
        .expect("header");

    send(&transport("graph", true, Some(client)), mail);
}

#[rstest]
#[case::highest("high", PRIORITY_HIGHEST)]
#[case::high("high", PRIORITY_HIGH)]
#[case::normal("normal", PRIORITY_NORMAL)]
#[case::low("low", PRIORITY_LOW)]
#[case::lowest("low", PRIORITY_LOWEST)]
fn testImportance(#[case] expected: &'static str, #[case] priority: i64) {
    let client = client(move |message| {
        assert_eq!(&Value::from(expected), get(message, "importance"));
    });

    let mut mail = text_mail();
    mail.priority(priority).expect("priority");

    send(&transport("graph", true, Some(client)), mail);
}

#[test]
fn testNonSuccessCodeThrown() {
    let client = callback_client(|_, _, _| empty_response(503));

    let mut mail = text_mail();
    mail.get_headers_mut()
        .add_header("X-Prio", "1")
        .expect("header");

    let error = transport("graph", true, Some(client))
        .send(&SharedMessage::new(mail), None)
        .expect_err("an HttpTransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert!(error.message().starts_with("Unable to send an email"));
}

#[test]
fn testSendPutsTheSenderInOnePathSegment() {
    let requested_url = Arc::new(Mutex::new(None));
    let seen = requested_url.clone();
    let client = callback_client(move |_, url, _| {
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(url.to_owned());
        empty_response(202)
    });
    let mut mail = Email::new(None, None);
    mail.from(["jane%40example.org/messages/1/forward#@symfony.com"])
        .expect("from");
    mail.to(["bob@symfony.com"]).expect("to");
    mail.subject("Hello!").expect("subject");
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");

    send(&transport("graph", false, Some(client)), mail);

    assert_eq!(
        Some("https://graph/v1.0/users/jane%2540example.org%2Fmessages%2F1%2Fforward%23@symfony.com/sendMail".to_owned()),
        *requested_url.lock().unwrap_or_else(PoisonError::into_inner)
    );
}

#[test]
fn testInlineAttachmentWithContentId() {
    let mut part =
        DataPart::new("content", Some(b"logo.png"), Some("image/png"), None).expect("a part");
    part.as_inline();
    part.set_content_id("test_cid@symfony")
        .expect("a content id");
    let mut email = mail();
    email
        .html(
            Some(Body::from("<img src=\"cid:test_cid@symfony\">")),
            "utf-8",
        )
        .expect("html")
        .add_part(part);

    let body = exchange(
        |client| transport("graph", false, Some(client)),
        email,
        None,
        ("", 202),
    )
    .body;

    assert_eq!(
        "logo.png",
        string_of(path(&body, "message.attachments.0.name"))
    );
    assert_eq!(
        "test_cid@symfony",
        string_of(path(&body, "message.attachments.0.contentId"))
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
        |client| transport("graph", false, Some(client)),
        |body| string_of(path(body, "message.attachments.0.contentId")),
        name,
        expected,
    );
}

#[test]
fn testHtmlBodyEqualToZero() {
    let mut email = zero_bodies();
    email.text(Some(Body::from("foo")), "utf-8").expect("text");

    let body = exchange(
        |client| transport("graph", false, Some(client)),
        email,
        None,
        ("", 202),
    )
    .body;

    assert_eq!("0", string_of(path(&body, "message.body.content")));
}

#[test]
fn testNamesEqualToZero() {
    let body = exchange(
        |client| transport("graph", false, Some(client)),
        zero_names(),
        None,
        ("{}", 200),
    )
    .body;

    assert_json(
        r#"{"emailAddress":{"address":"foo@example.com","name":"0"}}"#,
        path(&body, "message.sender"),
    );
    assert_json(
        r#"[{"emailAddress":{"address":"bar@example.com","name":"0"}}]"#,
        path(&body, "message.toRecipients"),
    );
}
