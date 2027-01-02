//! Port of Symfony\Component\Mailer\Bridge\Mailtrap\Tests\Transport\MailtrapApiTransportTest.php.
//!
//! Upstream: symfony/mailtrap-mailer Tests/Transport/MailtrapApiTransportTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, json};
use php2rs_rustfony_mailtrap_mailer::transport::MailtrapApiTransport;
use rstest::rstest;
use symfony_mailer::exception::Class;
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::test::api::{
    assert_error_without_message, assert_json, at, callback_client, envelope as api_envelope,
    exchange, json_body, json_response, mail, path, template_email, zero_names,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

const HTTP_TRANSPORT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\HttpTransportException";
const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Mailer\\Exception\\TransportException";

/// `new MailtrapApiTransport($token, $client, null, null, $inboxId)`.
fn transport(
    token: &str,
    client: Option<SharedHttpClient>,
    inbox_id: Option<i64>,
) -> MailtrapApiTransport {
    MailtrapApiTransport::new(token, client, None, None, inbox_id).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

/// `new Envelope(new Address('alice@system.com'), [new
/// Address('bob@system.com')])`.
fn envelope() -> EnvelopeRef {
    EnvelopeRef::new(
        Envelope::new(
            address("alice@system.com", ""),
            vec![address("bob@system.com", "")],
        )
        .expect("envelope"),
    )
}

/// `json_decode($json, true)`.
fn decoded(json: &str) -> Value {
    json::decode_assoc(json.as_bytes(), 512, false).expect("JSON")
}

/// The mail of the send tests.
fn hello_mail() -> Email {
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("kevin@symfony.com", "Kevin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    mail
}

#[rstest]
#[case::live(transport("KEY", None, None), "mailtrap+api://send.api.mailtrap.io")]
#[case::live_host(
    transport("KEY", None, None).set_host(Some("example.com")),
    "mailtrap+api://example.com"
)]
#[case::live_host_port(
    transport("KEY", None, None).set_host(Some("example.com")).set_port(Some(99)),
    "mailtrap+api://example.com:99"
)]
#[case::sandbox(
    transport("KEY", None, Some(123_456)),
    "mailtrap+sandbox://sandbox.api.mailtrap.io/?inboxId=123456"
)]
#[case::sandbox_host(
    transport("KEY", None, Some(123_456)).set_host(Some("example.com")),
    "mailtrap+sandbox://example.com/?inboxId=123456"
)]
#[case::sandbox_host_port(
    transport("KEY", None, Some(123_456)).set_host(Some("example.com")).set_port(Some(99)),
    "mailtrap+sandbox://example.com:99/?inboxId=123456"
)]
#[case::sandbox_again(
    transport("KEY", None, Some(123_456)),
    "mailtrap+sandbox://sandbox.api.mailtrap.io/?inboxId=123456"
)]
fn testToString(#[case] transport: MailtrapApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    let payload = MailtrapApiTransport::get_payload(&email, &envelope()).expect("payload");

    assert!(payload.contains_key(&Key::from("headers")));
    assert!(decoded(r#"{"foo":"bar"}"#).identical(at(&payload, "headers")));
}

/// A send of `hello_mail()` that checks the request to `expected_url`.
fn send_to(expected_url: &'static str, inbox_id: Option<i64>) {
    let client = callback_client(move |method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(expected_url, url);

        let body = json_body(options);
        assert!(
            decoded(r#"{"email":"fabpot@symfony.com","name":"Fabien"}"#)
                .identical(at(&body, "from"))
        );
        assert!(
            decoded(r#"[{"email":"kevin@symfony.com","name":"Kevin"}]"#).identical(at(&body, "to"))
        );
        assert!(Value::from("Hello!").identical(at(&body, "subject")));
        assert!(Value::from("Hello There!").identical(at(&body, "text")));

        json_response(&Value::Array(PhpArray::new()), 200)
    });

    transport("KEY", Some(client), inbox_id)
        .send(&SharedMessage::new(hello_mail()), None)
        .expect("sent");
}

#[test]
fn testSendToLiveApi() {
    send_to("https://send.api.mailtrap.io/api/send", None);
}

#[test]
fn testSendToSandboxApi() {
    send_to(
        "https://sandbox.api.mailtrap.io/api/send/123456",
        Some(123_456),
    );
}

#[test]
fn testSendThrowsForErrorResponse() {
    let client =
        callback_client(|_, _, _| json_response(&decoded(r#"{"errors":["i'm a teapot"]}"#), 418));

    let error = transport("KEY", Some(client), None)
        .set_port(Some(8984))
        .send(&SharedMessage::new(hello_mail()), None)
        .expect_err("an HttpTransportException");

    assert!(error.is_a(HTTP_TRANSPORT_EXCEPTION));
    assert!(
        error
            .message()
            .contains("Unable to send email: \"i'm a teapot\" (status code 418).")
    );
}

#[test]
fn testTagAndMetadataHeaders() {
    let mut email = Email::new(None, None);
    let headers = email.get_headers_mut();
    headers
        .add(TagHeader::create("password-reset").expect("tag"))
        .expect("add");
    headers
        .add(MetadataHeader::create("Color", "blue").expect("metadata"))
        .expect("add");
    headers
        .add(MetadataHeader::create("Client-ID", "12345").expect("metadata"))
        .expect("add");

    let payload = MailtrapApiTransport::get_payload(&email, &envelope()).expect("payload");

    assert!(!payload.contains_key(&Key::from("Headers")));
    assert!(payload.contains_key(&Key::from("category")));
    assert!(payload.contains_key(&Key::from("custom_variables")));

    assert!(Value::from("password-reset").identical(at(&payload, "category")));
    assert!(
        decoded(r#"{"Color":"blue","Client-ID":"12345"}"#)
            .identical(at(&payload, "custom_variables"))
    );
}

#[test]
fn testMultipleTagsAreNotAllowed() {
    let mut email = Email::new(None, None);
    let headers = email.get_headers_mut();
    headers
        .add(TagHeader::create("tag1").expect("tag"))
        .expect("add");
    headers
        .add(TagHeader::create("tag2").expect("tag"))
        .expect("add");

    let error =
        MailtrapApiTransport::get_payload(&email, &envelope()).expect_err("a TransportException");

    assert!(error.is_a(TRANSPORT_EXCEPTION));
}

const TEMPLATE: &str = "813e39e9-49b6-4560-a5d9-b7ffb0a5486f";

#[test]
fn testRemoteTemplate() {
    let payload = MailtrapApiTransport::get_payload(
        &template_email(TEMPLATE, r#"{"firstName": "Fabien"}"#),
        &envelope(),
    )
    .expect("payload");

    assert_eq!(&Value::from(TEMPLATE), at(&payload, "template_uuid"));
    assert_eq!(
        &decoded(r#"{"firstName": "Fabien"}"#),
        at(&payload, "template_variables")
    );
    for key in ["subject", "text", "html"] {
        assert!(!payload.contains_key(&Key::from(key)));
    }
}

/// The message of the `InvalidArgumentException` of `getPayload()`.
fn payload_error(email: &Email) -> String {
    let error = MailtrapApiTransport::get_payload(email, &envelope())
        .expect_err("an InvalidArgumentException");
    assert_eq!(&Class::InvalidArgument, error.class());
    error.message().to_string()
}

#[test]
fn testRemoteTemplateRejectsSubject() {
    let mut email = template_email(TEMPLATE, "[]");
    email.subject("Hello!").expect("subject");

    assert_eq!(
        "Mailtrap does not support overriding the subject of a template; define the subject in the template itself.",
        payload_error(&email)
    );
}

#[test]
fn testRemoteTemplateRejectsCategory() {
    let mut email = template_email(TEMPLATE, "[]");
    email
        .get_headers_mut()
        .add(TagHeader::create("some-category").expect("tag"))
        .expect("header");

    assert_eq!(
        "Mailtrap does not allow a category when using a template; define the category in the template itself.",
        payload_error(&email)
    );
}

#[test]
fn testSendToTheRecipientsOfTheEnvelope() {
    let mut email = mail("from@example.com", &["to@example.com"]);
    email
        .subject("Hello!")
        .expect("subject")
        .cc(["cc@example.com"])
        .expect("cc")
        .bcc(["bcc@example.com"])
        .expect("bcc")
        .text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");

    let body = exchange(
        |client| transport("KEY", Some(client), None),
        email,
        Some(&api_envelope(
            "from@example.com",
            &["redirect@example.com", "cc@example.com", "bcc@example.com"],
        )),
        ("{}", 200),
    )
    .body;

    assert_json(r#"[{"email":"redirect@example.com"}]"#, path(&body, "to"));
    assert_json(r#"[{"email":"cc@example.com"}]"#, path(&body, "cc"));
    assert_json(r#"[{"email":"bcc@example.com"}]"#, path(&body, "bcc"));
}

#[test]
fn testNameEqualToZero() {
    let body = exchange(
        |client| transport("KEY", Some(client), None),
        zero_names(),
        None,
        ("{}", 200),
    )
    .body;

    assert_json(
        r#"{"email":"foo@example.com","name":"0"}"#,
        path(&body, "from"),
    );
    assert_json(
        r#"[{"email":"bar@example.com","name":"0"}]"#,
        path(&body, "to"),
    );
}

#[test]
fn testSendThrowsForErrorResponseWithoutErrors() {
    assert_error_without_message(
        |client| transport("KEY", Some(client), None),
        r#"Unable to send email: "{"error":"Internal Server Error"}" (status code 500)."#,
    );
}
