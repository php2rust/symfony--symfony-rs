//! Port of Symfony\Component\Mailer\Bridge\Azure\Tests\Transport\AzureApiTransportTest.php.
//!
//! Upstream: symfony/azure-mailer Tests/Transport/AzureApiTransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value, base64};
use php2rs_rustfony_azure_mailer::transport::AzureApiTransport;
use rstest::rstest;
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::test::api::{
    assert_error_without_message, assert_inline_content_id, assert_json, at, callback_client,
    exchange, get, json_body, json_response, path, string_of, strings_of, tracked_email,
    zero_names,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

/// `new Envelope(new Address('alice@system.com'), [new Address('bob@system.com')])`.
fn envelope() -> EnvelopeRef {
    EnvelopeRef::new(
        Envelope::new(
            address("alice@system.com", ""),
            vec![address("bob@system.com", "")],
        )
        .expect("envelope"),
    )
}

fn id_response() -> Value {
    let mut response = PhpArray::new();
    response.insert("id", Value::from("foobar"));
    Value::Array(response)
}

#[rstest]
#[case::resource(
    AzureApiTransport::with_defaults("KEY", "ACS_RESOURCE_NAME").expect("transport"),
    "azure+api://ACS_RESOURCE_NAME.communication.azure.com"
)]
#[case::port(
    AzureApiTransport::with_defaults("KEY", "ACS_RESOURCE_NAME")
        .expect("transport")
        .set_host(Some("example.com"))
        .set_port(Some(99)),
    "azure+api://example.com:99"
)]
#[case::default_port(
    AzureApiTransport::with_defaults("KEY", "ACS_RESOURCE_NAME")
        .expect("transport")
        .set_host(Some("example.com"))
        .set_port(Some(443)),
    "azure+api://example.com"
)]
fn testToString(#[case] transport: AzureApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    let transport =
        AzureApiTransport::with_defaults("KEY", "ACS_RESOURCE_NAME").expect("transport");
    let payload = transport.get_payload(&email, &envelope()).expect("payload");

    let headers = at(&payload, "headers");
    assert!(matches!(headers, Value::Array(_)));
    assert_eq!("bar", string_of(get(headers, "foo")));
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://my-acs-resource.communication.azure.com/emails:send?api-version=2023-03-31",
            url
        );

        let body = json_body(options);
        let message = at(&body, "content");
        assert_eq!("normal", string_of(at(&body, "importance")));
        assert_eq!("fabpot@symfony.com", string_of(at(&body, "senderAddress")));
        let to = get(get(at(&body, "recipients"), "to"), 0);
        assert_eq!("Saif Eddin", string_of(get(to, "displayName")));
        assert_eq!("saif.gmati@symfony.com", string_of(get(to, "address")));
        assert_eq!("Hello!", string_of(get(message, "subject")));
        assert_eq!("Hello There!", string_of(get(message, "plainText")));

        let mut attachment = PhpArray::new();
        attachment.insert("name", Value::from("Hello There!"));
        attachment.insert("contentInBase64", Value::from(base64::encode(b"content")));
        attachment.insert("contentType", Value::from("text/plain"));
        assert_eq!(
            &Value::Array(PhpArray::list([Value::Array(attachment)])),
            at(&body, "attachments")
        );

        json_response(&id_response(), 202)
    });

    let transport = AzureApiTransport::new(
        "KEY",
        "my-acs-resource",
        true,
        "2023-03-31",
        Some(client),
        None,
        None,
    )
    .expect("transport");

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    mail.attach("content", Some(b"Hello There!"), Some("text/plain"))
        .expect("attach");

    let message = transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testInlineAttachment() {
    let mut inline_part =
        DataPart::new("image-content", Some(b"image.png"), Some("image/png"), None).expect("part");
    inline_part.as_inline();
    let expected_cid = inline_part.get_content_id().expect("cid");

    let seen = Arc::new(Mutex::new(None));
    let record = Arc::clone(&seen);
    let client = callback_client(move |_, _, options| {
        let body = json_body(options);
        *record.lock().unwrap_or_else(PoisonError::into_inner) = Some(body);
        json_response(&id_response(), 202)
    });

    let transport = AzureApiTransport::new(
        "KEY",
        "my-acs-resource",
        false,
        "2023-03-31",
        Some(client),
        None,
        None,
    )
    .expect("transport");

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail.html(
        Some(Body::from(format!("<img src=\"cid:{expected_cid}\">"))),
        "utf-8",
    )
    .expect("html");
    mail.add_part(inline_part);

    transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent");

    let body = seen
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .expect("a request");
    let Value::Array(attachments) = at(&body, "attachments") else {
        panic!("attachments");
    };
    assert_eq!(1, attachments.len());
    let attachment = get(at(&body, "attachments"), 0);
    assert_eq!("image.png", string_of(get(attachment, "name")));
    assert_eq!(expected_cid, string_of(get(attachment, "contentId")));
    assert!(get(attachment, "content_id").is_null());
}

#[test]
fn testTagAndMetadataHeaders() {
    let mut email = Email::new(None, None);
    let headers = email.get_headers_mut();
    headers
        .add(TagHeader::create("category-one").expect("tag"))
        .expect("add");
    headers
        .add(MetadataHeader::create("Color", "blue").expect("metadata"))
        .expect("add");
    headers
        .add(MetadataHeader::create("Client-ID", "12345").expect("metadata"))
        .expect("add");

    let transport =
        AzureApiTransport::with_defaults("KEY", "ACS_RESOURCE_NAME").expect("transport");
    let payload = transport.get_payload(&email, &envelope()).expect("payload");

    let Value::Array(headers) = at(&payload, "headers") else {
        panic!("headers");
    };
    assert_eq!(3, headers.len());
    assert_eq!("category-one", string_of(at(headers, "X-Tag")));
    assert_eq!("blue", string_of(at(headers, "X-Metadata-Color")));
    assert_eq!("12345", string_of(at(headers, "X-Metadata-Client-ID")));
}

#[test]
fn testItDoesNotAllowToAddResourceNameWithDot() {
    let Err(error) = AzureApiTransport::with_defaults("KEY", "ACS_RESOURCE_NAME.") else {
        panic!("an \\Exception");
    };
    assert!(
        error
            .message()
            .contains("Resource name must not end with a dot \".\"")
    );
}

#[test]
fn testRequestIsSignedWithTheCurrentDate() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_234_567_890);

    let client = callback_client(|_, _, options| {
        let headers = at(options, "normalized_headers");
        for name in ["x-ms-date", "repeatability-first-sent"] {
            assert_eq!(
                vec![format!("{name}: Fri, 13 Feb 2009 23:31:30 GMT")],
                strings_of(get(headers, name))
            );
        }

        json_response(&id_response(), 202)
    });

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");

    AzureApiTransport::new(
        "KEY",
        "my-acs-resource",
        true,
        "2023-03-31",
        Some(client),
        None,
        None,
    )
    .expect("transport")
    .send(&SharedMessage::new(mail), None)
    .expect("sent");
}

/// `userEngagementTrackingDisabled` and `headers` of the payload of an
/// email with a tracking header, for a transport with `disable_tracking`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the flags of the data set"
)]
fn tracking(disable_tracking: bool, opens: bool, clicks: bool) -> (Value, Value) {
    let payload = AzureApiTransport::new(
        "KEY",
        "ACS_RESOURCE_NAME",
        disable_tracking,
        "2023-03-31",
        None,
        None,
        None,
    )
    .expect("transport")
    .get_payload(&tracked_email(Some(opens), Some(clicks)), &envelope())
    .expect("payload");

    (
        at(&payload, "userEngagementTrackingDisabled").clone(),
        at(&payload, "headers").clone(),
    )
}

#[test]
fn testTrackingHeaderOverridesDefaultTrackingAndIsNotForwarded() {
    assert_eq!(
        (Value::Bool(false), Value::Null),
        tracking(true, true, true)
    );
    assert_eq!(
        (Value::Bool(true), Value::Null),
        tracking(true, false, false)
    );
}

#[test]
fn testTrackingHeaderDisablesCombinedFlagWhenEitherAspectIsFalse() {
    assert_eq!(Value::Bool(true), tracking(false, true, false).0);
}

#[rstest]
#[case::word(Some("logo"), Some("logo"))]
#[case::file_name(Some("my-logo.min-2.png"), Some("my-logo.min-2.png"))]
#[case::name_with_an_at_sign(Some("logo@2x-dark.min-2.png"), Some("logo@2x-dark.min-2.png"))]
#[case::no_name(None, None)]
#[case::name_with_a_space(Some("my logo.png"), None)]
#[case::name_with_a_trailing_line_feed(Some("logo.png\n"), None)]
#[case::name_with_consecutive_dots(Some("logo..png"), None)]
fn testInlineAttachmentWithoutContentId(
    #[case] name: Option<&str>,
    #[case] expected: Option<&str>,
) {
    assert_inline_content_id(
        |client| {
            AzureApiTransport::new(
                "KEY",
                "my-acs-resource",
                false,
                "2023-03-31",
                Some(client),
                None,
                None,
            )
            .expect("transport")
        },
        |body| string_of(path(body, "attachments.0.contentId")),
        name,
        expected,
    );
}

#[test]
fn testSendThrowsForErrorResponseWithoutErrorDetails() {
    assert_error_without_message(
        |client| {
            AzureApiTransport::new(
                "KEY",
                "my-acs-resource",
                false,
                "2023-03-31",
                Some(client),
                None,
                None,
            )
            .expect("transport")
        },
        r#"Unable to send an email: {"error":"Internal Server Error"} (code 500)."#,
    );
}

#[test]
fn testNamesEqualToZero() {
    let body = exchange(
        |client| {
            AzureApiTransport::new(
                "KEY",
                "my-acs-resource",
                false,
                "2023-03-31",
                Some(client),
                None,
                None,
            )
            .expect("transport")
        },
        zero_names(),
        None,
        ("{}", 200),
    )
    .body;

    assert_json(
        r#"[{"address":"bar@example.com","displayName":"0"}]"#,
        path(&body, "recipients.to"),
    );
}
