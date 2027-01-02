//! Port of Symfony\Component\Mailer\Bridge\Resend\Tests\Transport\ResendApiTransportTest.php.
//!
//! Upstream: symfony/resend-mailer Tests/Transport/ResendApiTransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, base64};
use php2rs_rustfony_resend_mailer::transport::ResendApiTransport;
use rstest::rstest;
use symfony_http_client::mock_http_client::Returned;
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::test::api::{
    array, assert_inline_content_id, assert_json, at, callback_client, exchange, get, header_line,
    json_body, json_response, mail, path, string_of, strings_of, template_email, zero_bodies,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

fn transport(client: Option<SharedHttpClient>) -> ResendApiTransport {
    ResendApiTransport::new("ACCESS_KEY", client, None, None).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

fn foobar_response() -> Returned {
    let mut response = PhpArray::new();
    response.insert("id", Value::from("foobar"));
    json_response(&Value::Array(response), 200)
}

/// `new Envelope(new Address('alice@system.com', 'Alice'), [new
/// Address('bob@system.com', 'Bob')])`.
fn envelope() -> EnvelopeRef {
    EnvelopeRef::new(
        Envelope::new(
            address("alice@system.com", "Alice"),
            vec![address("bob@system.com", "Bob")],
        )
        .expect("envelope"),
    )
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

fn send(transport: &ResendApiTransport, mail: Email) -> String {
    transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message")
        .get_message_id()
        .to_owned()
}

#[rstest]
#[case::default(transport(None), "resend+api://api.resend.com")]
#[case::host(transport(None).set_host(Some("example.com")), "resend+api://example.com")]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "resend+api://example.com:99"
)]
fn testToString(#[case] transport: ResendApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(MetadataHeader::create("custom", "custom_value_1").expect("metadata"))
        .expect("header")
        .add(TagHeader::create("TagInHeaders").expect("tag"))
        .expect("header")
        .add_text_header("x-custom-id", "1")
        .expect("header")
        .add_parameterized_header(
            "x-custom-params",
            "custom",
            [("param1", Some("foo")), ("param2", Some("bar"))],
        )
        .expect("header")
        .add_text_header("foo", "bar")
        .expect("header");

    let payload = ResendApiTransport::get_payload(&email, &envelope()).expect("payload");

    let mut tag = PhpArray::new();
    tag.insert("name", Value::from("custom"));
    tag.insert("value", Value::from("custom_value_1"));
    assert_eq!(
        &Value::Array(PhpArray::list([Value::Array(tag)])),
        at(&payload, "tags")
    );
    let headers = at(&payload, "headers");
    assert!(get(headers, "X-Metadata-custom").is_null());
    assert_eq!(&Value::from("TagInHeaders"), get(headers, "X-Tag"));
    assert_eq!(&Value::from("1"), get(headers, "x-custom-id"));
    assert_eq!(
        &Value::from("custom; param1=foo; param2=bar"),
        get(headers, "x-custom-params")
    );
    assert_eq!(&Value::from("bar"), get(headers, "foo"));
}

#[test]
fn testCustomHeadersAreNotFolded() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("X-Name", "Тони Старк из Мстителей")
        .expect("header")
        .add_parameterized_header(
            "X-Params",
            "custom",
            [("name", Some("Тони Старк из Мстителей"))],
        )
        .expect("header");

    let payload = ResendApiTransport::get_payload(&email, &envelope()).expect("payload");
    let headers = at(&payload, "headers");

    assert_eq!(
        "=?utf-8?Q?=D0=A2=D0=BE=D0=BD=D0=B8_=D0=A1=D1=82=D0=B0?= =?utf-8?Q?=D1=80=D0=BA_=D0=B8=D0=B7_=D0=9C=D1=81=D1=82=D0=B8=D1=82=D0=B5?= =?utf-8?Q?=D0=BB=D0=B5=D0=B9?=",
        string_of(get(headers, "X-Name"))
    );
    assert_eq!(
        "custom; name*0*=utf-8''%D0%A2%D0%BE%D0%BD%D0%B8%20%D0%A1%D1%82%D0%B0; name*1*=%D1%80%D0%BA%20%D0%B8%D0%B7%20%D0%9C%D1%81; name*2*=%D1%82%D0%B8%D1%82%D0%B5%D0%BB%D0%B5%D0%B9",
        string_of(get(headers, "X-Params"))
    );
}

#[test]
fn testSenderAndReturnPathAreNotSentAsCustomHeaders() {
    let mut email = Email::new(None, None);
    email
        .from([address("fabpot@symfony.com", "")])
        .expect("from");
    email
        .sender(address("sender@symfony.com", "Тони Старк из Мстителей"))
        .expect("sender");
    email
        .return_path(address("bounce@symfony.com", ""))
        .expect("return-path");
    email
        .to([address("tony.stark@marvel.com", "")])
        .expect("to");
    let envelope =
        EnvelopeRef::new(Envelope::create(&SharedMessage::new(email.clone())).expect("envelope"));

    let payload = ResendApiTransport::get_payload(&email, &envelope).expect("payload");

    assert_eq!(
        "\"Тони Старк из Мстителей\" <sender@symfony.com>",
        string_of(at(&payload, "from"))
    );
    assert!(at(&payload, "headers").is_null());
}

#[test]
fn testSendThrowsForErrorResponse() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.resend.com:8984/emails", url);
        assert!(header_line(options, 2).contains("Accept: */*"));

        let mut response = PhpArray::new();
        response.insert("message", Value::from("i'm a teapot"));
        json_response(&Value::Array(response), 418)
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
        assert_eq!("https://api.resend.com:8984/emails", url);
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

    assert_eq!("foobar", send(&transport, mail));
}

#[test]
fn testSendQuotesTheNamesOfAddresses() {
    let payload = Arc::new(Mutex::new(PhpArray::new()));
    let seen = Arc::clone(&payload);
    let client = callback_client(move |_, _, options| {
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = json_body(options);

        foobar_response()
    });
    let transport = transport(Some(client));
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.from([address("fabpot@symfony.com", "Potencier, Fabien")])
        .expect("from");
    mail.to([address(
        "tony.stark@marvel.com",
        "Stark, Tony <tony@stark.example>",
    )])
    .expect("to");
    mail.cc([address("pepper.potts@marvel.com", "Pepper \"Pep\" Potts")])
        .expect("cc");
    mail.bcc([address("happy.hogan@marvel.com", "Avengers: Happy Hogan")])
        .expect("bcc");
    mail.reply_to([address("jarvis@marvel.com", "J.A.R.V.I.S.")])
        .expect("reply-to");
    mail.text(Some(Body::from("Hello here!")), "utf-8")
        .expect("text");

    send(&transport, mail);

    let payload = payload.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(
        "\"Potencier, Fabien\" <fabpot@symfony.com>",
        string_of(at(&payload, "from"))
    );
    assert_eq!(
        vec!["\"Stark, Tony <tony@stark.example>\" <tony.stark@marvel.com>"],
        strings_of(at(&payload, "to"))
    );
    assert_eq!(
        vec!["\"Pepper \\\"Pep\\\" Potts\" <pepper.potts@marvel.com>"],
        strings_of(at(&payload, "cc"))
    );
    assert_eq!(
        vec!["\"Avengers: Happy Hogan\" <happy.hogan@marvel.com>"],
        strings_of(at(&payload, "bcc"))
    );
    assert_eq!(
        vec!["\"J.A.R.V.I.S.\" <jarvis@marvel.com>"],
        strings_of(at(&payload, "reply_to"))
    );
}

#[test]
fn testReplyToIsNotSentAgainAsACustomHeader() {
    let mut email = Email::new(None, None);
    email
        .reply_to([
            address("tony.stark@marvel.com", "Тони Старк из Мстителей"),
            address("pepper.potts@marvel.com", ""),
        ])
        .expect("reply-to");

    let payload = ResendApiTransport::get_payload(&email, &envelope()).expect("payload");

    assert_eq!(
        vec![
            "\"Тони Старк из Мстителей\" <tony.stark@marvel.com>",
            "pepper.potts@marvel.com"
        ],
        strings_of(at(&payload, "reply_to"))
    );
    assert!(get(at(&payload, "headers"), "Reply-To").is_null());
}

/// IDN (internationalized domain names) like kältetechnik-xyz.de need to be
/// transformed to ACE (ASCII Compatible Encoding) e.g.
/// xn--kltetechnik-xyz-0kb.de, otherwise resend api answers with 400 http
/// code.
#[test]
fn testSendForIdnDomains() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.resend.com:8984/emails", url);
        assert!(header_line(options, 2).contains("Accept: */*"));

        let body = json_body(options);
        // to
        assert_eq!(
            "\"Kältetechnik Xyz\" <kältetechnik@xn--kltetechnik-xyz-0kb.de>",
            string_of(get(at(&body, "to"), 0))
        );
        // sender
        let from = string_of(at(&body, "from"));
        assert!(from.contains("info@xn--kltetechnik-xyz-0kb.de"));
        assert!(from.contains("Kältetechnik Xyz"));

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
fn testRemoteTemplate() {
    let payload = ResendApiTransport::get_payload(
        &template_email("tpl_123", r#"{"firstName": "Fabien"}"#),
        &envelope(),
    )
    .expect("payload");

    assert_eq!(
        &array(r#"{"id": "tpl_123", "variables": {"firstName": "Fabien"}}"#),
        at(&payload, "template")
    );
    for key in ["subject", "text", "html"] {
        assert!(!payload.contains_key(&Key::from(key)));
    }
}

#[test]
fn testRemoteTemplateWithSubject() {
    let mut email = template_email("tpl_123", "[]");
    email.subject("Hello!").expect("subject");

    let payload = ResendApiTransport::get_payload(&email, &envelope()).expect("payload");

    assert_eq!(&Value::from("Hello!"), at(&payload, "subject"));
    assert_eq!(&array(r#"{"id": "tpl_123"}"#), at(&payload, "template"));
}

#[test]
fn testSendPreservesZeroBodies() {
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
fn testInlineAttachmentWithContentId() {
    let mut image =
        DataPart::new("image", Some(b"logo.png"), Some("image/png"), None).expect("a part");
    image.as_inline();
    let content_id = image.get_content_id().expect("a content id");
    let mut email = mail("fabpot@symfony.com", &["tony.stark@marvel.com"]);
    email
        .subject("Hello!")
        .expect("subject")
        .html(
            Some(Body::from(format!("<img src=\"cid:{content_id}\">"))),
            "utf-8",
        )
        .expect("html")
        .add_part(image)
        .attach("attachment", Some(b"invoice.txt"), Some("text/plain"))
        .expect("an attachment");

    let body = exchange(
        |client| transport(Some(client)),
        email,
        None,
        (r#"{"id":"foobar"}"#, 200),
    )
    .body;

    assert_json(
        &format!(
            r#"[{{"filename":"logo.png","content":"{}","content_id":"{content_id}"}},{{"filename":"invoice.txt","content":"{}"}}]"#,
            base64::encode(b"image"),
            base64::encode(b"attachment"),
        ),
        path(&body, "attachments"),
    );
}

/// `str_repeat('a', 128)`.
const LONG_NAME: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[rstest]
#[case::word(Some("logo"), Some("logo"))]
#[case::file_name(Some("my-logo.min-2.png"), Some("my-logo.min-2.png"))]
#[case::name_with_an_at_sign(Some("logo@2x-dark.min-2.png"), Some("logo@2x-dark.min-2.png"))]
#[case::longest_name(Some(&LONG_NAME[1..]), Some(&LONG_NAME[1..]))]
#[case::name_that_is_too_long(Some(LONG_NAME), None)]
#[case::no_name(None, None)]
#[case::name_with_a_space(Some("my logo.png"), None)]
#[case::name_with_a_trailing_line_feed(Some("logo.png\n"), None)]
fn testInlineAttachmentWithoutContentId(
    #[case] name: Option<&str>,
    #[case] expected: Option<&str>,
) {
    assert_inline_content_id(
        |client| transport(Some(client)),
        |body| string_of(path(body, "attachments.0.content_id")),
        name,
        expected,
    );
}
