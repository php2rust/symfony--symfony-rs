//! Port of Symfony\Component\Mailer\Bridge\Mailgun\Tests\Transport\MailgunHttpTransportTest.php.
//!
//! Upstream: symfony/mailgun-mailer Tests/Transport/MailgunHttpTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mailgun_mailer::transport::{MailgunHttpTransport, add_mailgun_headers};
use rstest::rstest;
use symfony_mailer::SharedMessage;
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::test::api::{
    assert_error_without_message, at, callback_client, json_response, string_of,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mime::header::Header;
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

use super::has_header;

fn transport(region: Option<&str>, client: Option<SharedHttpClient>) -> MailgunHttpTransport {
    MailgunHttpTransport::new("ACCESS_KEY", "symfony", region, client, None, None)
        .expect("transport")
}

fn domain_transport(region: Option<&str>) -> MailgunHttpTransport {
    MailgunHttpTransport::new("ACCESS_KEY", "DOMAIN", region, None, None, None).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

fn hello_mail() -> Email {
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    mail
}

/// `$header->toString()`.
fn line(header: &Header) -> String {
    String::from_utf8(header.to_string().expect("a line")).expect("UTF-8")
}

#[rstest]
#[case::default(
    domain_transport(None),
    "mailgun+https://api.mailgun.net?domain=DOMAIN"
)]
#[case::region(
    domain_transport(Some("us-east-1")),
    "mailgun+https://api.us-east-1.mailgun.net?domain=DOMAIN"
)]
#[case::host(
    domain_transport(None).set_host(Some("example.com")),
    "mailgun+https://example.com?domain=DOMAIN"
)]
#[case::host_port(
    domain_transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "mailgun+https://example.com:99?domain=DOMAIN"
)]
fn testToString(#[case] transport: MailgunHttpTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://api.us-east-1.mailgun.net:8984/v3/symfony/messages.mime",
            url
        );
        assert!(has_header(options, "Basic YXBpOkFDQ0VTU19LRVk="));

        let content = string_of(at(options, "body"));
        assert!(content.contains("Subject: Hello!"));
        assert!(content.contains("To: Saif Eddin <saif.gmati@symfony.com>"));
        assert!(content.contains("From: Fabien <fabpot@symfony.com>"));
        assert!(content.contains("Hello There!"));

        let mut body = PhpArray::new();
        body.insert("id", Value::from("foobar"));
        json_response(&Value::Array(body), 200)
    });
    let transport = transport(Some("us-east-1"), Some(client)).set_port(Some(8984));

    let message = transport
        .send(&SharedMessage::new(hello_mail()), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testSendThrowsForErrorResponse() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.mailgun.net:8984/v3/symfony/messages.mime", url);
        assert!(has_header(options, "Basic YXBpOkFDQ0VTU19LRVk="));

        let mut body = PhpArray::new();
        body.insert("message", Value::from("i'm a teapot"));
        json_response(&Value::Array(body), 418)
    });
    let transport = transport(Some("us"), Some(client)).set_port(Some(8984));

    let error = transport
        .send(&SharedMessage::new(hello_mail()), None)
        .expect_err("an HttpTransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert!(
        error
            .message()
            .contains("Unable to send an email: i'm a teapot (code 418).")
    );
}

#[test]
fn testTagAndMetadataHeaders() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header")
        .add(TagHeader::create("password-reset").expect("tag"))
        .expect("header")
        .add(TagHeader::create("product-name").expect("tag"))
        .expect("header")
        .add(MetadataHeader::create("Color", "blue").expect("metadata"))
        .expect("header")
        .add(MetadataHeader::create("Client-ID", "12345").expect("metadata"))
        .expect("header");

    // addMailgunHeaders() of a MailgunHttpTransport('key', 'domain')
    add_mailgun_headers(email.get_headers_mut()).expect("headers");

    let headers = email.get_headers();
    assert_eq!(4, headers.to_array().expect("lines").len());
    assert_eq!("foo: bar", line(headers.get("foo").expect("foo")));
    let tags: Vec<String> = headers.all_named("X-Mailgun-Tag").map(line).collect();
    assert_eq!(
        vec![
            "X-Mailgun-Tag: password-reset".to_owned(),
            "X-Mailgun-Tag: product-name".to_owned()
        ],
        tags
    );
    assert_eq!(
        "X-Mailgun-Variables: {\"Color\":\"blue\",\"Client-ID\":\"12345\"}",
        line(headers.get("X-Mailgun-Variables").expect("variables"))
    );
}

#[test]
fn testSendThrowsForErrorResponseWithoutMessage() {
    assert_error_without_message(
        |client| transport(Some("us"), Some(client)),
        r#"Unable to send an email: {"error":"Internal Server Error"} (code 500)."#,
    );
}
