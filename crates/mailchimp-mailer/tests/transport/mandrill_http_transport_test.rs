//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Tests\Transport\MandrillHttpTransportTest.php.
//!
//! Upstream: symfony/mailchimp-mailer Tests/Transport/MandrillHttpTransportTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_mailchimp_mailer::transport::{MandrillHttpTransport, add_mandrill_headers};
use rstest::rstest;
use symfony_mailer::test::api::{
    assert_error_without_message, at, callback_client, get, json_body, string_of,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;

use super::{assert_mandrill_headers, foobar_response, hello_mail, tagged_email, teapot_response};

fn transport(client: Option<SharedHttpClient>) -> MandrillHttpTransport {
    MandrillHttpTransport::new("KEY", client, None, None).expect("transport")
}

#[rstest]
#[case::default(transport(None), "mandrill+https://mandrillapp.com")]
#[case::host(transport(None).set_host(Some("example.com")), "mandrill+https://example.com")]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "mandrill+https://example.com:99"
)]
fn testToString(#[case] transport: MandrillHttpTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://mandrillapp.com/api/1.0/messages/send-raw.json",
            url
        );

        let body = json_body(options);
        let message = string_of(at(&body, "raw_message"));
        assert_eq!(&Value::from("KEY"), at(&body, "key"));
        assert_eq!(&Value::from("Fabien"), at(&body, "from_name"));
        assert_eq!(&Value::from("fabpot@symfony.com"), at(&body, "from_email"));
        assert_eq!(
            &Value::from("saif.gmati@symfony.com"),
            get(at(&body, "to"), 0)
        );

        assert!(message.contains("Subject: Hello!"));
        assert!(message.contains("To: Saif Eddin <saif.gmati@symfony.com>"));
        assert!(message.contains("From: Fabien <fabpot@symfony.com>"));
        assert!(message.contains("Hello There!"));

        foobar_response()
    });

    let message = transport(Some(client))
        .send(&hello_mail(), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testSendThrowsForErrorResponse() {
    let client = callback_client(|_, _, _| teapot_response());

    let error = transport(Some(client))
        .send(&hello_mail(), None)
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
    let mut email = tagged_email();

    // addMandrillHeaders() of a MandrillHttpTransport('key')
    add_mandrill_headers(email.get_headers_mut()).expect("headers");

    assert_mandrill_headers(&email);
}

#[test]
fn testSendThrowsForErrorResponseWithoutMessage() {
    assert_error_without_message(
        |client| transport(Some(client)),
        r#"Unable to send an email: {"error":"Internal Server Error"} (code 500)."#,
    );
}
