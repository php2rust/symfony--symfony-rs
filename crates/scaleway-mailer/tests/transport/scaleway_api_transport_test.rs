//! Port of Symfony\Component\Mailer\Bridge\Scaleway\Tests\Transport\ScalewayApiTransportTest.php.
//!
//! Upstream: symfony/scaleway-mailer Tests/Transport/ScalewayApiTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, base64};
use php2rs_rustfony_scaleway_mailer::transport::ScalewayApiTransport;
use rstest::rstest;
use symfony_mailer::SharedMessage;
use symfony_mailer::test::api::{
    assert_error_without_message, assert_json, at, callback_client, exchange, get, header_line,
    json_body, json_response, path, string_of, strings_of, zero_bodies, zero_names,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

fn transport(region: Option<&str>, client: Option<SharedHttpClient>) -> ScalewayApiTransport {
    ScalewayApiTransport::new(
        "PROJECT_ID",
        "TOKEN",
        region.map(str::to_owned),
        client,
        None,
        None,
    )
    .expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

fn name_and_email(value: &Value) -> (String, String) {
    (
        string_of(get(value, "email")),
        string_of(get(value, "name")),
    )
}

#[rstest]
#[case::default(transport(None, None), "scaleway+api://api.scaleway.com@PROJECT_ID")]
#[case::region(
    transport(Some("fr-par"), None),
    "scaleway+api://api.scaleway.com@PROJECT_ID?region=fr-par"
)]
#[case::host(
    transport(None, None).set_host(Some("example.com")),
    "scaleway+api://example.com@PROJECT_ID"
)]
#[case::host_port(
    transport(None, None).set_host(Some("example.com")).set_port(Some(99)),
    "scaleway+api://example.com:99@PROJECT_ID"
)]
fn testToString(#[case] transport: ScalewayApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://api.scaleway.com:8984/transactional-email/v1alpha1/regions/fr-par/emails",
            url
        );
        assert!(header_line(options, 0).contains("X-Auth-Token: TOKEN"));

        let body = json_body(options);
        assert_eq!(
            ("fabpot@symfony.com".to_owned(), "Fabien".to_owned()),
            name_and_email(at(&body, "from"))
        );
        assert_eq!(
            ("saif.gmati@symfony.com".to_owned(), "Saif Eddin".to_owned()),
            name_and_email(get(at(&body, "to"), 0))
        );
        assert_eq!("Hello!", string_of(at(&body, "subject")));
        assert_eq!("Hello There!", string_of(at(&body, "text")));
        let attachments = at(&body, "attachments");
        assert_eq!(1, strings_of(attachments).len());
        let attachment = get(attachments, 0);
        assert_eq!("attachment.txt", string_of(get(attachment, "name")));
        assert_eq!("text/plain", string_of(get(attachment, "type")));
        assert_eq!(
            base64::encode(b"some attachment"),
            string_of(get(attachment, "content"))
        );
        let header = get(at(&body, "additional_headers"), 0);
        assert_eq!("Reply-To", string_of(get(header, "key")));
        assert!(string_of(get(header, "value")).contains("foo@bar.fr"));

        let mut email = PhpArray::new();
        email.insert("message_id", Value::from("foobar"));
        let mut response = PhpArray::new();
        response.insert(
            "emails",
            Value::Array(PhpArray::list([Value::Array(email)])),
        );
        json_response(&Value::Array(response), 200)
    });
    let transport = transport(Some("fr-par"), Some(client)).set_port(Some(8984));

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail.reply_to([address("foo@bar.fr", "Foo")])
        .expect("reply to");
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    mail.add_part(
        DataPart::new(
            "some attachment",
            Some(b"attachment.txt"),
            Some("text/plain"),
            None,
        )
        .expect("part"),
    );

    let message = transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testSendThrowsForErrorResponse() {
    let client = callback_client(|_, _, _| {
        let mut response = PhpArray::new();
        response.insert("message", Value::from("i'm a teapot"));
        json_response(&Value::Array(response), 418)
    });
    let transport = transport(Some("fr-par"), Some(client));

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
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
fn testSendThrowsForErrorResponseWithoutMessage() {
    assert_error_without_message(
        |client| transport(None, Some(client)),
        r#"Unable to send an email: {"error":"Internal Server Error"} (code 500)."#,
    );
}

#[test]
fn testBodiesEqualToZero() {
    let body = exchange(
        |client| transport(None, Some(client)),
        zero_bodies(),
        None,
        ("{}", 200),
    )
    .body;

    assert_eq!("0", string_of(path(&body, "text")));
    assert_eq!("0", string_of(path(&body, "html")));
}

#[test]
fn testNamesEqualToZero() {
    let body = exchange(
        |client| transport(None, Some(client)),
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
