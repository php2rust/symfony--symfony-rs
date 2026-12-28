//! Tests of the Mandrill transports.
//!
//! Upstream: none

mod mandrill_api_transport_test;
mod mandrill_http_transport_test;
mod mandrill_smtp_transport_test;
mod mandrill_transport_factory_test;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_client::mock_http_client::Returned;
use symfony_mailer::SharedMessage;
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::test::api::json_response;
use symfony_mime::header::Header;
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

pub fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

/// The mail of the send tests.
pub fn hello_mail() -> SharedMessage {
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    SharedMessage::new(mail)
}

/// `new JsonMockResponse([['_id' => 'foobar']], ['http_code' => 200])`.
pub fn foobar_response() -> Returned {
    let mut first = PhpArray::new();
    first.insert("_id", Value::from("foobar"));
    json_response(&Value::Array(PhpArray::list([Value::Array(first)])), 200)
}

/// The teapot error response of `testSendThrowsForErrorResponse`.
pub fn teapot_response() -> Returned {
    let mut body = PhpArray::new();
    body.insert("status", Value::from("error"));
    body.insert("message", Value::from("i'm a teapot"));
    body.insert("code", Value::from(418));
    json_response(&Value::Array(body), 418)
}

/// `$header->toString()`.
pub fn line(header: &Header) -> String {
    String::from_utf8(header.to_string().expect("a line")).expect("UTF-8")
}

/// The email of the `testTagAndMetadataHeaders` tests of the HTTP and
/// SMTP transports.
pub fn tagged_email() -> Email {
    let mut email = Email::new(None, None);
    let headers = email.get_headers_mut();
    headers.add_text_header("foo", "bar").expect("header");
    headers
        .add(TagHeader::create("password-reset,user").expect("tag"))
        .expect("add");
    headers
        .add(TagHeader::create("another").expect("tag"))
        .expect("add");
    headers
        .add(MetadataHeader::create("Color", "blue").expect("metadata"))
        .expect("add");
    headers
        .add(MetadataHeader::create("Client-ID", "12345").expect("metadata"))
        .expect("add");
    email
}

/// The checks of the `testTagAndMetadataHeaders` tests of the HTTP and
/// SMTP transports, after `addMandrillHeaders()`.
pub fn assert_mandrill_headers(email: &Email) {
    let headers = email.get_headers();
    assert_eq!(3, headers.to_array().expect("lines").len());
    assert_eq!("foo: bar", line(headers.get("FOO").expect("foo")));
    assert_eq!(
        "X-MC-Tags: password-reset,user,another",
        line(headers.get("X-MC-Tags").expect("tags"))
    );
    assert_eq!(
        "X-MC-Metadata: {\"Color\":\"blue\",\"Client-ID\":\"12345\"}",
        line(headers.get("X-MC-Metadata").expect("metadata"))
    );
}
