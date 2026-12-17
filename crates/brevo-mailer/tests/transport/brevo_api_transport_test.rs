//! Port of Symfony\Component\Mailer\Bridge\Brevo\Tests\Transport\BrevoApiTransportTest.php.
//!
//! Upstream: symfony/brevo-mailer Tests/Transport/BrevoApiTransportTest.php

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_brevo_mailer::transport::BrevoApiTransport;
use symfony_http_client::mock_http_client::Returned;
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::test::api::{at, callback_client, get, header_line, json_body, json_response};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

fn transport(client: Option<SharedHttpClient>) -> BrevoApiTransport {
    BrevoApiTransport::new("ACCESS_KEY", client, None, None).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

fn array(pairs: &[(&str, &str)]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, Value::from(*value));
    }
    Value::Array(array)
}

fn foobar_response() -> Returned {
    json_response(&array(&[("messageId", "foobar")]), 201)
}

fn hello_email() -> Email {
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail
}

fn send(transport: &BrevoApiTransport, mail: Email) -> Option<String> {
    transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message")
        .get_message_id()
        .map(ToOwned::to_owned)
}

#[rstest]
#[case::default(transport(None), "brevo+api://api.brevo.com")]
#[case::host(transport(None).set_host(Some("example.com")), "brevo+api://example.com")]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "brevo+api://example.com:99"
)]
fn testToString(#[case] transport: BrevoApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCustomHeader() {
    let json = r#"{"\"custom_header_1":"custom_value_1"}"#;

    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(MetadataHeader::create("custom", json).expect("metadata"))
        .expect("header")
        .add(TagHeader::create("TagInHeaders").expect("tag"))
        .expect("header")
        .add_text_header("templateId", "1")
        .expect("header")
        .add_parameterized_header(
            "params",
            "params",
            [("param1", Some("foo")), ("param2", Some("bar"))],
        )
        .expect("header")
        .add_text_header("foo", "bar")
        .expect("header");
    let envelope = EnvelopeRef::new(
        Envelope::new(
            address("alice@system.com", "Alice"),
            vec![address("bob@system.com", "Bob")],
        )
        .expect("envelope"),
    );

    let payload = BrevoApiTransport::get_payload(&email, &envelope).expect("payload");

    let headers = at(&payload, "headers");
    assert_eq!(&Value::from(json), get(headers, "X-Mailin-Custom"));

    assert_eq!(&Value::from("TagInHeaders"), get(at(&payload, "tags"), 0));
    assert_eq!(&Value::Int(1), at(&payload, "templateId"));
    let params = at(&payload, "params");
    assert_eq!(&Value::from("foo"), get(params, "param1"));
    assert_eq!(&Value::from("bar"), get(params, "param2"));
    assert_eq!(&Value::from("bar"), get(headers, "foo"));
}

#[test]
fn testSendThrowsForErrorResponse() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.brevo.com:8984/v3/smtp/email", url);
        assert!(header_line(options, 2).contains("Accept: */*"));

        json_response(&array(&[("message", "i'm a teapot")]), 418)
    });

    let transport = transport(Some(client)).set_port(Some(8984));

    let mut mail = hello_email();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");

    let error = transport
        .send(&SharedMessage::new(mail), None)
        .expect_err("an HttpTransportException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert_eq!(
        "Unable to send an email: i'm a teapot (code 418).",
        error.message()
    );
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.brevo.com:8984/v3/smtp/email", url);
        assert!(header_line(options, 2).contains("Accept: */*"));

        foobar_response()
    });

    let transport = transport(Some(client)).set_port(Some(8984));

    let mut mail = hello_email();
    mail.text(Some(Body::from("Hello here!")), "utf-8")
        .expect("text");
    mail.html(Some(Body::from("Hello there!")), "utf-8")
        .expect("html");
    mail.add_cc([address("foo@bar.fr", "")]).expect("cc");
    mail.add_bcc([address("foo@bar.fr", "")]).expect("bcc");
    mail.add_reply_to([address("foo@bar.fr", "")])
        .expect("reply-to");
    mail.add_part(DataPart::new("body", None, None, None).expect("part"));

    assert_eq!(Some("foobar".to_owned()), send(&transport, mail));
}

/// IDN (internationalized domain names) like kältetechnik-xyz.de need to be
/// transformed to ACE (ASCII Compatible Encoding) e.g.
/// xn--kltetechnik-xyz-0kb.de, otherwise brevo api answers with 400 http
/// code.
#[test]
fn testSendForIdnDomains() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.brevo.com:8984/v3/smtp/email", url);
        assert!(header_line(options, 2).contains("Accept: */*"));

        let body = json_body(options);
        // to
        let to = get(at(&body, "to"), 0);
        assert_eq!(
            &Value::from("kältetechnik@xn--kltetechnik-xyz-0kb.de"),
            get(to, "email")
        );
        assert_eq!(&Value::from("Kältetechnik Xyz"), get(to, "name"));
        // sender
        let sender = at(&body, "sender");
        assert_eq!(
            &Value::from("info@xn--kltetechnik-xyz-0kb.de"),
            get(sender, "email")
        );
        assert_eq!(&Value::from("Kältetechnik Xyz"), get(sender, "name"));

        foobar_response()
    });

    let transport = transport(Some(client)).set_port(Some(8984));

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address(
        "kältetechnik@kältetechnik-xyz.de",
        "Kältetechnik Xyz",
    )])
    .expect("to");
    mail.from([address("info@kältetechnik-xyz.de", "Kältetechnik Xyz")])
        .expect("from");
    mail.text(Some(Body::from("Hello here!")), "utf-8")
        .expect("text");
    mail.html(Some(Body::from("Hello there!")), "utf-8")
        .expect("html");

    assert_eq!(Some("foobar".to_owned()), send(&transport, mail));
}
