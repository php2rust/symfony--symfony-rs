//! Port of Symfony\Component\Mailer\Bridge\Mailomat\Tests\Transport\MailomatApiTransportTest.php.
//!
//! Upstream: symfony/mailomat-mailer Tests/Transport/MailomatApiTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mailomat_mailer::transport::MailomatApiTransport;
use rstest::rstest;
use symfony_http_client::mock_http_client::Returned;
use symfony_mailer::SharedMessage;
use symfony_mailer::test::api::{
    assert_error_without_message, assert_json, at, callback_client, envelope as api_envelope,
    exchange, get, json_body, json_response, mail, path, string_of, strings_of, zero_names,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

const KEY: &str = "K3Y";

fn transport(client: Option<SharedHttpClient>) -> MailomatApiTransport {
    MailomatApiTransport::new(KEY, client, None, None).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

fn foobar_response() -> Returned {
    let mut response = PhpArray::new();
    response.insert("messageUuid", Value::from("foobar"));
    json_response(&Value::Array(response), 202)
}

fn send(transport: &MailomatApiTransport, mail: Email) -> String {
    transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message")
        .get_message_id()
        .to_owned()
}

#[rstest]
#[case::default(transport(None), "mailomat+api://api.mailomat.swiss")]
#[case::host(transport(None).set_host(Some("example.com")), "mailomat+api://example.com")]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "mailomat+api://example.com:99"
)]
fn testToString(#[case] transport: MailomatApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.mailomat.swiss/message", url);
        let headers = strings_of(at(options, "headers"));
        assert!(headers.contains(&format!("Authorization: Bearer {KEY}")));
        assert!(headers.contains(&"Content-Type: application/json".to_owned()));
        assert!(headers.contains(&"Accept: application/json".to_owned()));

        let body = json_body(options);
        let field =
            |list: &str, index: i64, key: &str| string_of(get(get(at(&body, list), index), key));
        assert_eq!(
            "from@mailomat.swiss",
            string_of(get(at(&body, "from"), "email"))
        );
        assert_eq!("From Doe", string_of(get(at(&body, "from"), "name")));

        assert_eq!("to@mailomat.swiss", field("to", 0, "email"));
        assert_eq!("To Doe", field("to", 0, "name"));
        assert_eq!("to-simple@mailomat.swiss", field("to", 1, "email"));

        assert_eq!("cc@mailomat.swiss", field("cc", 0, "email"));
        assert_eq!("Cc Doe", field("cc", 0, "name"));
        assert_eq!("cc-simple@mailomat.swiss", field("cc", 1, "email"));

        assert_eq!("bcc@mailomat.swiss", field("bcc", 0, "email"));
        assert_eq!("Bcc Doe", field("bcc", 0, "name"));
        assert_eq!("bcc-simple@mailomat.swiss", field("bcc", 1, "email"));

        assert_eq!("replyto@mailomat.swiss", field("replyTo", 0, "email"));
        assert_eq!("ReplyTo Doe", field("replyTo", 0, "name"));
        assert_eq!(
            "replyto-simple@mailomat.swiss",
            field("replyTo", 1, "email")
        );

        assert_eq!("Hello!", string_of(at(&body, "subject")));
        assert_eq!("Hello There!", string_of(at(&body, "text")));
        assert_eq!("<p>Hello There!</p>", string_of(at(&body, "html")));

        foobar_response()
    });

    let transport = transport(Some(client));

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.from([address("from@mailomat.swiss", "From Doe")])
        .expect("from");
    mail.to([
        address("to@mailomat.swiss", "To Doe"),
        address("to-simple@mailomat.swiss", ""),
    ])
    .expect("to");
    mail.cc([
        address("cc@mailomat.swiss", "Cc Doe"),
        address("cc-simple@mailomat.swiss", ""),
    ])
    .expect("cc");
    mail.bcc([
        address("bcc@mailomat.swiss", "Bcc Doe"),
        address("bcc-simple@mailomat.swiss", ""),
    ])
    .expect("bcc");
    mail.reply_to([
        address("replyto@mailomat.swiss", "ReplyTo Doe"),
        address("replyto-simple@mailomat.swiss", ""),
    ])
    .expect("reply-to");
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    mail.html(Some(Body::from("<p>Hello There!</p>")), "utf-8")
        .expect("html");

    assert_eq!("foobar", send(&transport, mail));
}

#[test]
fn testSendWithInlineAttachments() {
    let mut image =
        DataPart::new("image", Some(b"logo.png"), Some("image/png"), None).expect("part");
    image.as_inline();
    let cid = image.get_content_id().expect("cid");
    let html = format!("<img src=\"cid:{cid}\"><img src=\"cid:photo.jpg\">");

    let expected_html = html.clone();
    let client = callback_client(move |_, _, options| {
        let body = json_body(options);
        assert_eq!(expected_html, string_of(at(&body, "html")));
        let attachments = at(&body, "attachments");
        assert_eq!(
            format!("cid:{cid}"),
            string_of(get(get(attachments, 0), "ContentID"))
        );
        assert_eq!(
            "cid:photo.jpg",
            string_of(get(get(attachments, 1), "ContentID"))
        );

        foobar_response()
    });

    let transport = transport(Some(client));

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.from([address("from@mailomat.swiss", "From Doe")])
        .expect("from");
    mail.to([address("to@mailomat.swiss", "To Doe")])
        .expect("to");
    mail.html(Some(Body::from(html)), "utf-8").expect("html");
    mail.add_part(image);
    mail.embed("photo", Some(b"photo.jpg"), Some("image/jpeg"))
        .expect("embed");

    assert_eq!("foobar", send(&transport, mail));
}

#[test]
fn testSendThrowsForErrorResponse() {
    let client = callback_client(|_, _, _| {
        let violation = |property_path: &str, message: &str| {
            let mut violation = PhpArray::new();
            violation.insert("propertyPath", Value::from(property_path));
            violation.insert("message", Value::from(message));
            Value::Array(violation)
        };
        let mut response = PhpArray::new();
        response.insert("status", Value::Int(422));
        response.insert(
            "violations",
            Value::Array(PhpArray::list([
                violation("", "You must specify either text or html"),
                violation("from", "Dieser Wert sollte nicht null sein."),
                violation("to[1].email", "Dieser Wert sollte nicht leer sein."),
                violation("subject", "Dieser Wert sollte nicht leer sein."),
            ])),
        );
        json_response(&Value::Array(response), 422)
    });
    let transport = transport(Some(client)).set_port(Some(8984));

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("to@mailomat.swiss", "To Doe")])
        .expect("to");
    mail.from([address("from@mailomat.swiss", "From Doe")])
        .expect("from");
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");

    let error = transport
        .send(&SharedMessage::new(mail), None)
        .expect_err("an HttpTransportException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert!(error.message().contains("Unable to send an email: You must specify either text or html; (from) Dieser Wert sollte nicht null sein.; (to[1].email) Dieser Wert sollte nicht leer sein.; (subject) Dieser Wert sollte nicht leer sein. (code 422)"));
}

#[test]
fn testSendToTheRecipientsOfTheEnvelope() {
    let mut email = mail("from@mailomat.swiss", &["to@mailomat.swiss"]);
    email
        .subject("Hello!")
        .expect("subject")
        .cc(["cc@mailomat.swiss"])
        .expect("cc")
        .bcc(["bcc@mailomat.swiss"])
        .expect("bcc")
        .text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");

    let body = exchange(
        |client| transport(Some(client)),
        email,
        Some(&api_envelope(
            "from@mailomat.swiss",
            &[
                "redirect@mailomat.swiss",
                "cc@mailomat.swiss",
                "bcc@mailomat.swiss",
            ],
        )),
        ("{}", 200),
    )
    .body;

    assert_json(
        r#"[{"email":"redirect@mailomat.swiss"}]"#,
        path(&body, "to"),
    );
    assert_json(r#"[{"email":"cc@mailomat.swiss"}]"#, path(&body, "cc"));
    assert_json(r#"[{"email":"bcc@mailomat.swiss"}]"#, path(&body, "bcc"));
}

#[test]
fn testSendThrowsForErrorResponseWithoutViolations() {
    assert_error_without_message(
        |client| transport(Some(client)),
        r#"Unable to send an email: {"error":"Internal Server Error"} (code 500)."#,
    );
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
        path(&body, "to"),
    );
}
