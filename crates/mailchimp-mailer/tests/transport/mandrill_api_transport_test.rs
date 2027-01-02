//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Tests\Transport\MandrillApiTransportTest.php.
//!
//! Upstream: symfony/mailchimp-mailer Tests/Transport/MandrillApiTransportTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, json};
use php2rs_rustfony_mailchimp_mailer::transport::MandrillApiTransport;
use rstest::rstest;
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::test::api::{
    array, assert_error_without_message, at, callback_client, exchange, get, json_body, mail, path,
    template_email, tracked_email,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::Email;
use symfony_mime::part::{Body, DataPart};

use super::{address, foobar_response, hello_mail, teapot_response};

fn transport(key: &str, client: Option<SharedHttpClient>) -> MandrillApiTransport {
    MandrillApiTransport::new(key, client, None, None).expect("transport")
}

/// `new Envelope(new Address($sender), $recipients)`.
fn envelope(sender: &str, recipients: &[&str]) -> EnvelopeRef {
    EnvelopeRef::new(
        Envelope::new(
            address(sender, ""),
            recipients.iter().map(|r| address(r, "")).collect(),
        )
        .expect("envelope"),
    )
}

/// `getPayload()` of an `ACCESS_KEY` transport, through `ReflectionMethod`.
fn payload(email: &Email, envelope: &EnvelopeRef) -> PhpArray {
    transport("ACCESS_KEY", None)
        .get_payload(email, envelope)
        .expect("payload")
}

/// `getPayload()` with alice's envelope to bob.
fn alice_payload(email: &Email) -> PhpArray {
    payload(email, &envelope("alice@system.com", &["bob@system.com"]))
}

fn has_key(value: &Value, key: &str) -> bool {
    matches!(value, Value::Array(array) if array.contains_key(&Key::from(key)))
}

fn len(value: &Value) -> usize {
    match value {
        Value::Array(array) => array.len(),
        _ => 0,
    }
}

/// `assertSame($expected, $actual)` with `$expected` written as JSON.
fn assert_same_json(expected: &str, actual: &Value) {
    let expected = json::decode_assoc(expected.as_bytes(), 512, false).expect("JSON");
    assert!(expected.identical(actual), "{expected:?} !== {actual:?}");
}

#[rstest]
#[case::default(transport("KEY", None), "mandrill+api://mandrillapp.com")]
#[case::host(
    transport("KEY", None).set_host(Some("example.com")),
    "mandrill+api://example.com"
)]
#[case::host_port(
    transport("KEY", None).set_host(Some("example.com")).set_port(Some(99)),
    "mandrill+api://example.com:99"
)]
fn testToString(#[case] transport: MandrillApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    let payload = alice_payload(&email);
    let message = at(&payload, "message");

    assert!(payload.contains_key(&Key::from("message")));
    assert!(has_key(message, "headers"));
    assert_eq!(1, len(get(message, "headers")));
    assert_eq!(&Value::from("bar"), get(get(message, "headers"), "foo"));
}

#[test]
fn testSubaccountHeaderIsAddedToPayload() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("X-MC-Subaccount", "foo-bar")
        .expect("header");

    let payload = alice_payload(&email);
    let message = at(&payload, "message");

    assert!(has_key(message, "subaccount"));
    assert_eq!(&Value::from("foo-bar"), get(message, "subaccount"));
    assert!(!has_key(message, "headers"));
}

#[test]
fn testRecipientsOfAnEnvelopeKeepTheirType() {
    let mut email = Email::new(None, None);
    email
        .to(["alice@example.com", "bob@example.com"])
        .expect("to");
    email.cc(["carol@example.com"]).expect("cc");
    email
        .bcc(["dave@example.com", "bob@example.com"])
        .expect("bcc");
    let envelope = envelope(
        "bounces@example.com",
        &[
            "dave@example.com",
            "carol@example.com",
            "bob@example.com",
            "alice@example.com",
        ],
    );

    let payload = payload(&email, &envelope);

    assert_same_json(
        r#"[
            {"email": "dave@example.com", "type": "bcc"},
            {"email": "carol@example.com", "type": "cc"},
            {"email": "bob@example.com", "type": "to"},
            {"email": "alice@example.com", "type": "to"}
        ]"#,
        get(at(&payload, "message"), "to"),
    );
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://mandrillapp.com/api/1.0/messages/send.json", url);

        let body = json_body(options);
        let message = at(&body, "message");
        assert_eq!(&Value::from("KEY"), at(&body, "key"));
        assert_eq!(&Value::from("Fabien"), get(message, "from_name"));
        assert_eq!(
            &Value::from("fabpot@symfony.com"),
            get(message, "from_email")
        );
        assert_eq!(
            &Value::from("Saif Eddin"),
            get(get(get(message, "to"), 0), "name")
        );
        assert_eq!(
            &Value::from("saif.gmati@symfony.com"),
            get(get(get(message, "to"), 0), "email")
        );
        assert_eq!(&Value::from("Hello!"), get(message, "subject"));
        assert_eq!(&Value::from("Hello There!"), get(message, "text"));

        foobar_response()
    });

    let message = transport("KEY", Some(client))
        .send(&hello_mail(), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testSendThrowsForErrorResponse() {
    let client = callback_client(|_, _, _| teapot_response());

    let error = transport("KEY", Some(client))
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
    let mut email = Email::new(None, None);
    let headers = email.get_headers_mut();
    headers
        .add(TagHeader::create("password-reset").expect("tag"))
        .expect("add");
    headers
        .add(MetadataHeader::create("Color", "blue").expect("metadata"))
        .expect("add");
    headers
        .add(MetadataHeader::create("Client-ID", "12345").expect("metadata"))
        .expect("add");

    let payload = alice_payload(&email);
    let message = at(&payload, "message");

    assert!(payload.contains_key(&Key::from("message")));
    assert!(!has_key(message, "headers"));
    assert!(has_key(message, "tags"));
    assert_same_json(r#"["password-reset"]"#, get(message, "tags"));
    assert!(has_key(message, "metadata"));
    assert_same_json(
        r#"{"Color": "blue", "Client-ID": "12345"}"#,
        get(message, "metadata"),
    );
}

#[test]
fn testCanHaveMultipleTags() {
    let mut email = Email::new(None, None);
    let headers = email.get_headers_mut();
    headers
        .add(TagHeader::create("password-reset,user").expect("tag"))
        .expect("add");
    headers
        .add(TagHeader::create("another").expect("tag"))
        .expect("add");

    let payload = alice_payload(&email);
    let message = at(&payload, "message");

    assert!(payload.contains_key(&Key::from("message")));
    assert!(!has_key(message, "headers"));
    assert!(has_key(message, "tags"));
    assert_same_json(
        r#"["password-reset", "user", "another"]"#,
        get(message, "tags"),
    );
}

/// An email from `from@example.com` to `to@example.com` with the HTML
/// `html` and the inline image `image_part`.
fn image_email(html: String, image_part: DataPart) -> Email {
    let mut email = Email::new(None, None);
    email.from(["from@example.com"]).expect("from");
    email.to(["to@example.com"]).expect("to");
    email.html(Some(Body::from(html)), "utf-8").expect("html");
    email.add_part(image_part);
    email
}

#[test]
fn testInlineImageUsesContentIdAsName() {
    let mut image_part =
        DataPart::new("image-content", Some(b"logo.png"), Some("image/png"), None).expect("part");
    image_part.as_inline();
    let cid = image_part.get_content_id().expect("a content id");

    let email = image_email(format!("<img src=\"cid:{cid}\">"), image_part);
    let payload = payload(&email, &envelope("from@example.com", &["to@example.com"]));
    let message = at(&payload, "message");

    assert!(has_key(message, "images"));
    assert_eq!(1, len(get(message, "images")));
    // The HTML references "cid:<content-id>", so Mandrill's image "name" (which it
    // uses as the Content-ID) must match the part's Content-ID, not the filename.
    let name = get(get(get(message, "images"), 0), "name");
    assert_ne!(&Value::from("logo.png"), name);
    assert_eq!(&Value::from(cid.as_str()), name);
}

#[test]
fn testInlineImageWithoutContentIdKeepsFilenameAsName() {
    let mut image_part =
        DataPart::new("image-content", Some(b"logo.png"), Some("image/png"), None).expect("part");
    image_part.as_inline();

    let email = image_email("<img src=\"cid:logo.png\">".to_owned(), image_part);
    let payload = payload(&email, &envelope("from@example.com", &["to@example.com"]));
    let message = at(&payload, "message");

    assert!(has_key(message, "images"));
    assert_eq!(1, len(get(message, "images")));
    // The HTML references "cid:logo.png" and no Content-ID was set, so the image
    // "name" must keep matching the filename rather than an auto-generated Content-ID.
    assert_eq!(
        &Value::from("logo.png"),
        get(get(get(message, "images"), 0), "name")
    );
}

#[test]
fn testReturnPathDomainHeaderIsAddedToPayload() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("X-MC-ReturnPathDomain", "foo-bar")
        .expect("header");

    let payload = alice_payload(&email);
    let message = at(&payload, "message");

    assert_eq!(&Value::from("foo-bar"), get(message, "return_path_domain"));
    assert!(!has_key(message, "headers"));
}

#[test]
fn testSendRemoteTemplate() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://mandrillapp.com/api/1.0/messages/send-template.json",
            url
        );

        let body = json_body(options);
        assert_eq!(&Value::from("welcome"), at(&body, "template_name"));
        assert_eq!(&array("[]"), at(&body, "template_content"));
        let message = at(&body, "message");
        assert_eq!(
            &array(r#"[{"name": "firstName", "content": "Fabien"}]"#),
            get(message, "global_merge_vars")
        );
        assert!(!has_key(message, "subject"));
        assert!(get(message, "html").is_null());
        assert!(get(message, "text").is_null());

        foobar_response()
    });

    let mut mail = template_email("welcome", r#"{"firstName": "Fabien"}"#);
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");

    let message = transport("KEY", Some(client))
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testRemoteTemplateWithSubject() {
    let mut email = template_email("welcome", "[]");
    email.subject("Hello!").expect("subject");

    let payload = payload(
        &email,
        &envelope("fabpot@symfony.com", &["saif.gmati@symfony.com"]),
    );

    assert_eq!(&Value::from("welcome"), at(&payload, "template_name"));
    let message = at(&payload, "message");
    assert_eq!(&Value::from("Hello!"), get(message, "subject"));
    assert!(!has_key(message, "global_merge_vars"));
}

#[test]
fn testTrackingHeader() {
    for flag in [true, false] {
        let payload = Value::Array(alice_payload(&tracked_email(Some(flag), Some(flag))));

        assert_eq!(&Value::Bool(flag), path(&payload, "message.track_opens"));
        assert_eq!(&Value::Bool(flag), path(&payload, "message.track_clicks"));
    }
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    let payload = Value::Array(alice_payload(&tracked_email(Some(true), None)));

    assert_eq!(&Value::Bool(true), path(&payload, "message.track_opens"));
    assert!(!has_key(path(&payload, "message"), "track_clicks"));
}

/// Sends an email to two recipients; Mandrill answers `results`.
fn send_to_two(results: &str) -> symfony_mailer::Result<Option<symfony_mailer::SentMessage>> {
    let mut email = mail("a@example.org", &["b@example.org", "c@example.org"]);
    email
        .text(Some(Body::from("Alert")), "utf-8")
        .expect("text");
    exchange(
        |client| transport("KEY", Some(client)),
        email,
        None,
        (results, 200),
    )
    .sent
}

#[test]
fn testAllRecipientsRejected() {
    let error = send_to_two(
        r#"[{"_id":"first","status":"rejected","reject_reason":"unsigned"},{"_id":"second","status":"invalid"}]"#,
    )
    .expect_err("an HttpTransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert_eq!(
        "Unable to send an email: Mandrill rejected all recipients (unsigned, invalid).",
        error.message()
    );
}

#[rstest]
#[case::queued(r#""status":"queued""#)]
#[case::hard_bounce(r#""status":"rejected","reject_reason":"hard-bounce""#)]
#[case::soft_bounce(r#""status":"rejected","reject_reason":"soft-bounce""#)]
#[case::spam(r#""status":"rejected","reject_reason":"spam""#)]
#[case::unsub(r#""status":"rejected","reject_reason":"unsub""#)]
#[case::custom(r#""status":"rejected","reject_reason":"custom""#)]
fn testPartialDeliveriesAndDenylistedRecipientsDoNotTriggerFailover(#[case] second: &str) {
    let results = format!(r#"[{{"_id":"first","status":"invalid"}},{{"_id":"second",{second}}}]"#);

    assert!(send_to_two(&results).expect("sent").is_some());
}

#[test]
fn testSendThrowsForErrorResponseWithoutMessage() {
    assert_error_without_message(
        |client| transport("KEY", Some(client)),
        r#"Unable to send an email: {"error":"Internal Server Error"} (code 500)."#,
    );
}
