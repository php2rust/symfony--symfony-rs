//! Port of Symfony\Component\Mailer\Bridge\Postal\Tests\Transport\PostalApiTransportTest.php.
//!
//! Upstream: symfony/postal-mailer Tests/Transport/PostalApiTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, base64};
use php2rs_rustfony_postal_mailer::transport::PostalApiTransport;
use rstest::rstest;
use symfony_http_client::MockHttpClient;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_mailer::SharedMessage;
use symfony_mailer::test::api::{
    assert_error_without_message, at, exchange, get, header_line, json_body, json_response, mail,
    path, string_of, strings_of, zero_bodies,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

fn transport(client: Option<SharedHttpClient>) -> PostalApiTransport {
    PostalApiTransport::new("TOKEN", "postal.localhost", client, None, None).expect("transport")
}

#[rstest]
#[case::default_port(transport(None), "postal+api://postal.localhost")]
#[case::port_99(transport(None).set_port(Some(99)), "postal+api://postal.localhost:99")]
fn testToString(#[case] transport: PostalApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let client = MockHttpClient::new(
        ResponseFactory::callback(|method, url, options| {
            assert_eq!("POST", method);
            assert_eq!(
                "https://postal.localhost:8984/api/v1/send/message",
                String::from_utf8_lossy(url)
            );
            assert!(header_line(options, 0).contains("X-Server-API-Key: TOKEN"));

            let body = json_body(options);
            assert_eq!(
                "\"Fabien\" <fabpot@symfony.com>",
                string_of(at(&body, "from"))
            );
            assert_eq!(
                vec!["\"Saif Eddin\" <saif.gmati@symfony.com>"],
                strings_of(at(&body, "to"))
            );
            assert_eq!(
                vec!["\"Jeremy\" <jeremy@derusse.com>"],
                strings_of(at(&body, "cc"))
            );
            assert_eq!("Hello!", string_of(at(&body, "subject")));
            assert_eq!("Hello There!", string_of(at(&body, "plain_body")));
            assert_eq!("<h1>Hello There!</h1>", string_of(at(&body, "html_body")));
            let attachments = at(&body, "attachments");
            assert_eq!(1, strings_of(attachments).len());
            let attachment = get(attachments, 0);
            assert_eq!("attachment.txt", string_of(get(attachment, "name")));
            assert_eq!("text/plain", string_of(get(attachment, "content_type")));
            assert_eq!(
                base64::encode(b"some attachment"),
                string_of(get(attachment, "data"))
            );
            assert_eq!("\"Foo\" <foo@bar.fr>", string_of(at(&body, "reply_to")));

            let mut data = PhpArray::new();
            data.insert("message_id", Value::from("foobar"));
            let mut response = PhpArray::new();
            response.insert("data", Value::Array(data));
            Ok(json_response(&Value::Array(response), 200))
        }),
        None,
    );
    let transport = transport(Some(Arc::new(client))).set_port(Some(8984));

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([Address::new("saif.gmati@symfony.com", "Saif Eddin").expect("address")])
        .expect("to");
    mail.from([Address::new("fabpot@symfony.com", "Fabien").expect("address")])
        .expect("from");
    mail.cc([Address::new("jeremy@derusse.com", "Jeremy").expect("address")])
        .expect("cc");
    mail.reply_to([Address::new("foo@bar.fr", "Foo").expect("address")])
        .expect("reply to");
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    mail.html(Some(Body::from("<h1>Hello There!</h1>")), "utf-8")
        .expect("html");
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
    let client = MockHttpClient::new(
        ResponseFactory::callback(|_, _, _| {
            let mut response = PhpArray::new();
            response.insert("message", Value::from("i'm a teapot"));
            Ok(json_response(&Value::Array(response), 418))
        }),
        None,
    );
    let transport = transport(Some(Arc::new(client)));

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([Address::new("saif.gmati@symfony.com", "Saif Eddin").expect("address")])
        .expect("to");
    mail.from([Address::new("fabpot@symfony.com", "Fabien").expect("address")])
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
fn testSendThrowsWhenPostalReportsAnErrorInTheBody() {
    let mut email = mail("foo@example.com", &["bar@example.com"]);
    email
        .text(Some(Body::from("Hello")), "utf-8")
        .expect("text");

    let error = exchange(
        |client| transport(Some(client)),
        email,
        None,
        (
            r#"{"status":"error","data":{"message":"No recipients"}}"#,
            200,
        ),
    )
    .sent
    .expect_err("an HttpTransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert!(error.message().contains("No recipients"));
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

    assert_eq!("0", string_of(path(&body, "plain_body")));
    assert_eq!("0", string_of(path(&body, "html_body")));
}
