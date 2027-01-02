//! Port of Symfony\Component\Mailer\Bridge\Sweego\Tests\Transport\SweegoApiTransportTest.php.
//!
//! Upstream: symfony/sweego-mailer Tests/Transport/SweegoApiTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_sweego_mailer::transport::SweegoApiTransport;
use rstest::rstest;
use symfony_http_client::mock_http_client::Returned;
use symfony_mailer::header::MetadataHeader;
use symfony_mailer::test::api::{
    assert_json, at, callback_client, exchange, get, header_line, json_body, json_response, mail,
    path, string_of, zero_bodies, zero_names,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

fn transport(client: Option<SharedHttpClient>) -> SweegoApiTransport {
    SweegoApiTransport::new("ACCESS_KEY", client, None, None).expect("transport")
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
    json_response(&array(&[("transaction_id", "foobar")]), 200)
}

fn hello_email() -> Email {
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("tony.stark@marvel.com", "Tony Stark")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail
}

fn send(transport: &SweegoApiTransport, mail: Email) -> String {
    transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message")
        .get_message_id()
        .to_owned()
}

#[rstest]
#[case::default(transport(None), "sweego+api://api.sweego.io")]
#[case::host(transport(None).set_host(Some("example.com")), "sweego+api://example.com")]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "sweego+api://example.com:99"
)]
fn testToString(#[case] transport: SweegoApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCustomHeader() {
    let json = r#"{"custom_header_1":"custom_value_1"}"#;

    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(MetadataHeader::create("custom", json).expect("metadata"))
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

    let payload = SweegoApiTransport::get_payload(&email, &envelope).expect("payload");
    let headers = at(&payload, "headers");

    assert_eq!(&Value::from(json), get(headers, "X-Metadata-custom"));
    assert_eq!(&Value::from("1"), get(headers, "templateId"));
    assert_eq!(
        &Value::from("params; param1=foo; param2=bar"),
        get(headers, "params")
    );
    assert_eq!(&Value::from("bar"), get(headers, "foo"));
}

#[test]
fn testBccHeaderIsNotSentWhateverTheCaseOfItsName() {
    let mut email = Email::new(None, None);
    email.from([address("foo@example.com", "")]).expect("from");
    email.to([address("bar@example.com", "")]).expect("to");
    email
        .text(Some(Body::from("content")), "utf-8")
        .expect("text");
    email
        .get_headers_mut()
        .add_mailbox_list_header("BCC", ["baz@example.com"])
        .expect("header");
    let envelope =
        EnvelopeRef::new(Envelope::create(&SharedMessage::new(email.clone())).expect("envelope"));

    let payload = SweegoApiTransport::get_payload(&email, &envelope).expect("payload");

    assert_eq!(&Value::Array(PhpArray::new()), at(&payload, "headers"));
}

#[test]
fn testSendThrowsForErrorResponse() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.sweego.io:8984/send", url);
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
        "Unable to send an email: {\"message\":\"i'm a teapot\"} (code 418).",
        error.message()
    );
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.sweego.io:8984/send", url);
        assert!(header_line(options, 2).contains("Accept: */*"));

        let payload = json_body(options);
        assert_eq!(&Value::from("email"), at(&payload, "channel"));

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

    assert_eq!("foobar", send(&transport, mail));
}

#[test]
fn testSendWithReplyTo() {
    let client = callback_client(|_, _, options| {
        let payload = json_body(options);

        assert_eq!(
            &array(&[("email", "pepper@marvel.com"), ("name", "Pepper")]),
            at(&payload, "reply-to")
        );
        assert!(get(at(&payload, "headers"), "Reply-To").is_null());

        foobar_response()
    });

    let transport = transport(Some(client));

    let mut mail = hello_email();
    mail.reply_to([address("pepper@marvel.com", "Pepper")])
        .expect("reply-to");
    mail.text(Some(Body::from("Hello here!")), "utf-8")
        .expect("text");

    assert_eq!("foobar", send(&transport, mail));
}

/// IDN (internationalized domain names) like kältetechnik-xyz.de need to be
/// transformed to ACE (ASCII Compatible Encoding) e.g.
/// xn--kltetechnik-xyz-0kb.de, otherwise Sweego api answers with 400 http
/// code.
#[test]
fn testSendForIdnDomains() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.sweego.io:8984/send", url);
        assert!(header_line(options, 2).contains("Accept: */*"));

        let body = json_body(options);
        // to
        assert_eq!(
            &array(&[
                ("email", "kältetechnik@xn--kltetechnik-xyz-0kb.de"),
                ("name", "Kältetechnik Xyz"),
            ]),
            get(at(&body, "recipients"), 0)
        );
        // sender
        let from = at(&body, "from");
        assert!(
            symfony_mailer::test::api::string_of(get(from, "email"))
                .contains("info@xn--kltetechnik-xyz-0kb.de")
        );
        assert!(
            symfony_mailer::test::api::string_of(get(from, "name")).contains("Kältetechnik Xyz")
        );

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

    assert_eq!("foobar", send(&transport, mail));
}

#[test]
fn testSendWithCcAndBcc() {
    let client = callback_client(|_, _, options| {
        let payload = json_body(options);

        for (key, address) in [
            (
                "recipients",
                array(&[("email", "tony.stark@marvel.com"), ("name", "Tony Stark")]),
            ),
            (
                "cc",
                array(&[("email", "pepper@marvel.com"), ("name", "Pepper")]),
            ),
            ("bcc", array(&[("email", "nick.fury@marvel.com")])),
        ] {
            assert_eq!(&Value::Array(PhpArray::list([address])), at(&payload, key));
        }
        for name in ["Cc", "Bcc"] {
            assert!(get(at(&payload, "headers"), name).is_null());
        }

        foobar_response()
    });

    let transport = transport(Some(client));

    let mut mail = hello_email();
    mail.text(Some(Body::from("Hello here!")), "utf-8")
        .expect("text");
    mail.add_cc([address("pepper@marvel.com", "Pepper")])
        .expect("cc");
    mail.add_bcc(["nick.fury@marvel.com"]).expect("bcc");

    assert_eq!("foobar", send(&transport, mail));
}

#[test]
fn testSendWithCopyRecipients() {
    let mut email = mail("foo@example.com", &["bar@example.com"]);
    email
        .cc(["copy@example.com"])
        .expect("cc")
        .bcc(["blind@example.com"])
        .expect("bcc")
        .text(Some(Body::from("content")), "utf-8")
        .expect("text");

    let body = exchange(
        |client| transport(Some(client)),
        email,
        None,
        (r#"{"transaction_id":"123"}"#, 200),
    )
    .body;

    assert_json(
        r#"[{"email":"bar@example.com"}]"#,
        path(&body, "recipients"),
    );
    assert_json(r#"[{"email":"copy@example.com"}]"#, path(&body, "cc"));
    assert_json(r#"[{"email":"blind@example.com"}]"#, path(&body, "bcc"));
    assert_json("[]", path(&body, "headers"));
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

    assert_eq!("0", string_of(path(&body, "message-txt")));
    assert_eq!("0", string_of(path(&body, "message-html")));
}

#[test]
fn testNamesEqualToZero() {
    let body = exchange(
        |client| transport(Some(client)),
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
        path(&body, "recipients"),
    );
}
