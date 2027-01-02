//! Port of Symfony\Component\Mailer\Bridge\Mailjet\Tests\Transport\MailjetApiTransportTest.php.
//!
//! Upstream: symfony/mailjet-mailer Tests/Transport/MailjetApiTransportTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, json};
use php2rs_rustfony_mailjet_mailer::transport::MailjetApiTransport;
use rstest::rstest;
use symfony_http_client::mock_http_client::Returned;
use symfony_http_client::response::MockResponse;
use symfony_mailer::exception::Class;
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::test::api::{
    at, callback_client, exchange, get, has_key, json_response, mail, path, string_of,
    template_email, tracked_email, zero_bodies,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

const USER: &str = "u$er";
const PASSWORD: &str = "pa$s";
const HTTP_TRANSPORT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\HttpTransportException";

/// `new MailjetApiTransport(self::USER, self::PASSWORD, $client, sandbox: $sandbox)`.
fn transport(client: Option<SharedHttpClient>, sandbox: bool) -> MailjetApiTransport {
    MailjetApiTransport::new(USER, PASSWORD, client, None, None, sandbox).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

fn envelope(sender: Address, recipients: Vec<Address>) -> EnvelopeRef {
    EnvelopeRef::new(Envelope::new(sender, recipients).expect("envelope"))
}

/// `json_decode($json, true)`: an expected payload.
fn decoded(json: &str) -> Value {
    json::decode_assoc(json.as_bytes(), 512, false).expect("JSON")
}

/// `(new Email())->subject('Sending email to mailjet API')->replyTo(new
/// Address('qux@example.com', 'Qux'))` with the text headers `headers`.
fn mailjet_api_email(headers: &[(&str, &str)]) -> Email {
    let mut email = Email::new(None, None);
    email
        .subject("Sending email to mailjet API")
        .expect("subject");
    email
        .reply_to([address("qux@example.com", "Qux")])
        .expect("reply to");
    for (name, value) in headers {
        email
            .get_headers_mut()
            .add_text_header(name, *value)
            .expect("header");
    }
    email
}

/// `new Envelope(new Address('foo@example.com', 'Foo'), [new
/// Address('bar@example.com', 'Bar')])`.
fn foo_bar_envelope() -> EnvelopeRef {
    envelope(
        address("foo@example.com", "Foo"),
        vec![address("bar@example.com", "Bar")],
    )
}

/// The mail of the send tests.
fn foobar_mail() -> Email {
    let mut email = Email::new(None, None);
    email.from([address("foo@example.com", "")]).expect("from");
    email.to([address("bar@example.com", "")]).expect("to");
    email
        .text(Some(Body::from("foobar")), "utf-8")
        .expect("text");
    email
}

/// The `HttpTransportException` message of a send whose answer is
/// `response`.
fn send_error(response: impl Fn() -> Returned + Send + Sync + 'static) -> String {
    let client = callback_client(move |_, _, _| response());
    let error = transport(Some(client), false)
        .send(&SharedMessage::new(foobar_mail()), None)
        .expect_err("an HttpTransportException");
    assert!(error.is_a(HTTP_TRANSPORT_EXCEPTION));
    error.message().to_string()
}

/// `new MockResponse($body, $info)`.
fn mock_response(body: &str, info: &[(&str, Value)]) -> Returned {
    let mut array = PhpArray::new();
    for (key, value) in info {
        array.insert(*key, value.clone());
    }
    Returned::from(MockResponse::new(body, array))
}

#[rstest]
#[case::default(transport(None, false), "mailjet+api://api.mailjet.com")]
#[case::host(transport(None, false).set_host(Some("example.com")), "mailjet+api://example.com")]
#[case::sandbox(
    transport(None, true).set_host(Some("example.com")),
    "mailjet+api://example.com?sandbox=true"
)]
fn testToString(#[case] transport: MailjetApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testPayloadFormat() {
    let email = mailjet_api_email(&[
        ("X-authorized-header", "authorized"),
        // This header is forbidden
        ("X-MJ-TemplateLanguage", "forbidden"),
    ]);
    let envelope = envelope(
        address("foo@example.com", "Foo"),
        vec![
            address("bar@example.com", "Bar"),
            address("baz@example.com", "Baz"),
        ],
    );

    let payload = transport(None, false)
        .get_payload(&email, &envelope)
        .expect("payload");

    let Value::Array(messages) = at(&payload, "Messages") else {
        panic!("Messages is an array");
    };
    assert!(!messages.is_empty());

    let message = get(at(&payload, "Messages"), 0);
    assert_eq!(
        &Value::from("Sending email to mailjet API"),
        get(message, "Subject")
    );

    let headers = get(message, "Headers");
    assert_eq!(
        &Value::from("authorized"),
        get(headers, "X-authorized-header")
    );
    let Value::Array(headers) = headers else {
        panic!("Headers is an array");
    };
    assert!(!headers.contains_key(&Key::from("x-mj-templatelanguage")));
    assert!(!headers.contains_key(&Key::from("X-MJ-TemplateLanguage")));

    assert_eq!(
        &Value::from("foo@example.com"),
        get(get(message, "From"), "Email")
    );

    let recipients = get(message, "To");
    let Value::Array(list) = recipients else {
        panic!("To is an array");
    };
    assert_eq!(2, list.len());
    assert_eq!(
        &Value::from("bar@example.com"),
        get(get(recipients, 0), "Email")
    );
    // For Recipients, even if the name is filled, it is empty
    assert_eq!(&Value::from(""), get(get(recipients, 0), "Name"));
    assert_eq!(
        &Value::from("baz@example.com"),
        get(get(recipients, 1), "Email")
    );
    assert_eq!(&Value::from(""), get(get(recipients, 1), "Name"));

    let reply_to = get(message, "ReplyTo");
    assert!(matches!(reply_to, Value::Array(_)));
    assert_eq!(&Value::from("qux@example.com"), get(reply_to, "Email"));
    assert_eq!(&Value::from("Qux"), get(reply_to, "Name"));
}

#[test]
fn testSendSuccess() {
    let client = callback_client(|_, _, _| {
        json_response(
            &decoded(
                r#"{"Messages":[{"Status":"success","To":[{"Email":"passenger1@mailjet.com","MessageUUID":"7c5f9f29-42ba-4959-b19c-dcd8b2f327ca","MessageID":"576460756513665525","MessageHref":"https://api.mailjet.com/v3/message/576460756513665525"}]}]}"#,
            ),
            200,
        )
    });

    let sent_message = transport(Some(client), false)
        .send(&SharedMessage::new(foobar_mail()), None)
        .expect("sent")
        .expect("a SentMessage");

    assert_eq!("576460756513665525", sent_message.get_message_id());
}

#[test]
fn testSendWithDecodingException() {
    assert_eq!(
        "Unable to send an email: \"cannot-be-decoded\" (code 200).",
        send_error(|| mock_response("cannot-be-decoded", &[]))
    );
}

#[test]
fn testSendWithTransportException() {
    assert_eq!(
        "Could not reach the remote Mailjet server.",
        send_error(|| mock_response("", &[("error", Value::from("foo"))]))
    );
}

#[test]
fn testSendWithBadRequestResponse() {
    assert_eq!(
        "Unable to send an email: \"The To is mandatory but missing from the input\" (code 400).",
        send_error(|| json_response(
            &decoded(
                r#"{"Messages":[{"Errors":[{"ErrorIdentifier":"8e28ac9c-1fd7-41ad-825f-1d60bc459189","ErrorCode":"mj-0005","StatusCode":400,"ErrorMessage":"The To is mandatory but missing from the input","ErrorRelatedTo":["To"]}],"Status":"error"}]}"#,
            ),
            400,
        ))
    );
}

#[test]
fn testSendWithNoErrorMessageBadRequestResponse() {
    assert_eq!(
        "Unable to send an email: \"response-content\" (code 400).",
        send_error(|| mock_response("response-content", &[("http_code", Value::from(400))]))
    );
}

/// `getMalformedResponse()`.
#[rstest]
#[case::missing_messages_key(r#"{"foo":"bar"}"#)]
#[case::messages_is_not_an_array(r#"{"Messages":"bar"}"#)]
#[case::messages_is_an_empty_array(r#"{"Messages":[]}"#)]
fn testSendWithMalformedResponse(#[case] json: &'static str) {
    assert_eq!(
        format!("Unable to send an email: \"{json}\" malformed api response."),
        send_error(move || mock_response(json, &[]))
    );
}

#[test]
fn testReplyTo() {
    let mut email = Email::new(None, None);
    email.from([address("foo@example.com", "")]).expect("from");
    email.to([address("bar@example.com", "")]).expect("to");
    email
        .reply_to([
            address("qux@example.com", "Qux"),
            address("quux@example.com", "Quux"),
        ])
        .expect("reply to");
    let envelope = envelope(
        address("foo@example.com", ""),
        vec![address("bar@example.com", "")],
    );

    let error = transport(None, false)
        .get_payload(&email, &envelope)
        .expect_err("a TransportException");

    assert!(
        error
            .message()
            .contains("Mailjet's API only supports one Reply-To email, 2 given.")
    );
}

/// The payload `testHeaderToMessage` expects, with `SandBoxMode`
/// `sandbox`.
fn header_to_message_payload(sandbox: bool) -> Value {
    decoded(&format!(
        r#"{{"Messages":[{{"From":{{"Email":"foo@example.com","Name":"Foo"}},"To":[{{"Email":"bar@example.com","Name":""}}],"Subject":"Sending email to mailjet API","Attachments":[],"InlinedAttachments":[],"ReplyTo":{{"Email":"qux@example.com","Name":"Qux"}},"Headers":{{"X-authorized-header":"authorized"}},"TemplateLanguage":true,"TemplateID":12345,"TemplateErrorReporting":{{"Email":"errors@mailjet.com","Name":"Error Email"}},"TemplateErrorDeliver":true,"Variables":{{"varname1":"value1","varname2":"value2","varname3":"value3"}},"CustomID":"CustomValue","EventPayload":"Eticket,1234,row,15,seat,B","CustomCampaign":"SendAPI_campaign","DeduplicateCampaign":true,"Priority":2,"TrackClicks":"account_default","TrackOpens":"account_default"}}],"SandBoxMode":{sandbox}}}"#
    ))
}

#[rstest]
#[case::default(false)]
#[case::sandbox(true)]
fn testHeaderToMessage(#[case] sandbox: bool) {
    let email = mailjet_api_email(&[
        ("X-authorized-header", "authorized"),
        ("X-MJ-TemplateLanguage", "1"),
        ("X-MJ-TemplateID", "12345"),
        (
            "X-MJ-TemplateErrorReporting",
            r#"{"Email": "errors@mailjet.com","Name": "Error Email"}"#,
        ),
        ("X-MJ-TemplateErrorDeliver", "1"),
        (
            "X-MJ-Vars",
            r#"{"varname1": "value1","varname2": "value2", "varname3": "value3"}"#,
        ),
        ("X-MJ-CustomID", "CustomValue"),
        ("X-MJ-EventPayload", "Eticket,1234,row,15,seat,B"),
        ("X-Mailjet-Campaign", "SendAPI_campaign"),
        ("X-Mailjet-DeduplicateCampaign", "1"),
        ("X-Mailjet-Prio", "2"),
        ("X-Mailjet-TrackClick", "account_default"),
        ("X-Mailjet-TrackOpen", "account_default"),
    ]);

    let payload = transport(None, sandbox)
        .get_payload(&email, &foo_bar_envelope())
        .expect("payload");

    assert!(header_to_message_payload(sandbox).identical(&Value::Array(payload)));
}

#[test]
fn testTemplateErrorReportingHeaderSupportsSmtpRelayFormat() {
    let email = mailjet_api_email(&[("X-MJ-TemplateErrorReporting", "errors@mailjet.com")]);

    let payload = transport(None, false)
        .get_payload(&email, &foo_bar_envelope())
        .expect("payload");

    let expected = decoded(
        r#"{"Messages":[{"From":{"Email":"foo@example.com","Name":"Foo"},"To":[{"Email":"bar@example.com","Name":""}],"Subject":"Sending email to mailjet API","Attachments":[],"InlinedAttachments":[],"ReplyTo":{"Email":"qux@example.com","Name":"Qux"},"TemplateErrorReporting":{"Email":"errors@mailjet.com","Name":""}}],"SandBoxMode":false}"#,
    );
    assert!(expected.identical(&Value::Array(payload)));
}

/// The `InlinedAttachments` of a mail with one inline `text.txt` part
/// whose Content-ID is `content_id`, and its `ContentID`.
fn inlined_attachments(content_id: Option<&str>) -> (PhpArray, Value) {
    let mut image_part =
        DataPart::new("text-contents", Some(b"text.txt".as_slice()), None, None).expect("part");
    image_part.as_inline();
    if let Some(content_id) = content_id {
        image_part.set_content_id(content_id).expect("content id");
    }

    let mut email = Email::new(None, None);
    email.add_part(image_part);
    let envelope = envelope(
        address("alice@system.com", ""),
        vec![address("bob@system.com", "")],
    );

    let payload = transport(None, false)
        .get_payload(&email, &envelope)
        .expect("payload");

    let Value::Array(messages) = at(&payload, "Messages") else {
        panic!("Messages is an array");
    };
    assert_eq!(1, messages.len());
    let inlined = get(get(at(&payload, "Messages"), 0), "InlinedAttachments");
    let Value::Array(list) = inlined else {
        panic!("InlinedAttachments is an array");
    };
    (list.clone(), get(get(inlined, 0), "ContentID").clone())
}

#[test]
fn testInlineWithCustomContentId() {
    let (inlined, content_id) = inlined_attachments(Some("content-identifier@symfony"));

    assert!(Value::from("content-identifier@symfony").identical(&content_id));
    assert_eq!(1, inlined.len());
}

#[test]
fn testInlineWithoutCustomContentId() {
    let (inlined, content_id) = inlined_attachments(None);

    assert!(Value::from("text.txt").identical(&content_id));
    assert_eq!(1, inlined.len());
}

/// `getPayload($email, $envelope)['Messages'][0]`, through
/// `ReflectionMethod`.
fn first_message(email: &Email) -> Value {
    let payload = transport(None, false)
        .get_payload(email, &foo_bar_envelope())
        .expect("payload");
    path(&Value::Array(payload), "Messages.0").clone()
}

#[test]
fn testRemoteTemplate() {
    let message = first_message(&template_email("12345", r#"{"firstName": "Fabien"}"#));

    assert_eq!(&Value::Int(12345), get(&message, "TemplateID"));
    assert_eq!(&Value::Bool(true), get(&message, "TemplateLanguage"));
    assert_eq!(
        &decoded(r#"{"firstName": "Fabien"}"#),
        get(&message, "Variables")
    );
    for key in ["Subject", "TextPart", "HTMLPart"] {
        assert!(!has_key(&message, key));
    }
}

#[test]
fn testRemoteTemplateWithSubject() {
    let mut email = template_email("12345", "[]");
    email.subject("Hello!").expect("subject");

    let message = first_message(&email);

    assert_eq!(&Value::from("Hello!"), get(&message, "Subject"));
    assert_eq!(&Value::Int(12345), get(&message, "TemplateID"));
}

#[test]
fn testRemoteTemplateWithNonNumericReference() {
    let error = transport(None, false)
        .get_payload(&template_email("welcome", "[]"), &foo_bar_envelope())
        .expect_err("an InvalidArgumentException");

    assert_eq!(&Class::InvalidArgument, error.class());
    assert_eq!(
        "The Mailjet API expects a numeric template id, \"welcome\" given.",
        error.message()
    );
}

#[test]
fn testDeprecatedTemplateIdHeader() {
    let mut email = Email::new(None, None);
    email.subject("Hello!").expect("subject");
    email
        .get_headers_mut()
        .add_text_header("X-MJ-TemplateID", "12345")
        .expect("header");

    let (message, deprecations) = symfony_deprecation_contracts::collect(|| first_message(&email));

    assert_eq!(
        vec![
            "Since symfony/mailjet-mailer 8.2: Using the \"X-MJ-TemplateID\" email header to select a Mailjet template is deprecated, use a \"Symfony\\Component\\Mailer\\RemoteTemplateEmail\" instead.".to_owned()
        ],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect::<Vec<_>>()
    );
    assert_eq!(&Value::Int(12345), get(&message, "TemplateID"));
}

#[test]
fn testTrackingHeader() {
    for (flag, text) in [(true, "enabled"), (false, "disabled")] {
        let message = first_message(&tracked_email(Some(flag), Some(flag)));

        assert_eq!(&Value::from(text), get(&message, "TrackClicks"));
        assert_eq!(&Value::from(text), get(&message, "TrackOpens"));
    }
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    let message = first_message(&tracked_email(Some(false), None));

    assert_eq!(&Value::from("disabled"), get(&message, "TrackOpens"));
    assert!(!has_key(&message, "TrackClicks"));
}

#[test]
fn testExplicitMailjetTrackingHeadersOverrideTrackingHeaderRegardlessOfOrder() {
    let mut tracking_header_first = tracked_email(Some(false), Some(false));
    tracking_header_first
        .get_headers_mut()
        .add_text_header("X-Mailjet-TrackClick", "account_default")
        .expect("header");
    let mut native_header_first = Email::new(None, None);
    native_header_first
        .get_headers_mut()
        .add_text_header("X-Mailjet-TrackClick", "account_default")
        .expect("header")
        .add(TrackingHeader::create(Some(false), Some(false)).expect("tracking"))
        .expect("header");

    for email in [tracking_header_first, native_header_first] {
        let message = first_message(&email);
        assert_eq!(
            &Value::from("account_default"),
            get(&message, "TrackClicks")
        );
        assert_eq!(&Value::from("disabled"), get(&message, "TrackOpens"));
    }
}

#[test]
fn testSendThrowsWhenMailjetRejectsTheMessage() {
    let mut email = mail("foo@example.com", &["bar@example.com"]);
    email
        .text(Some(Body::from("Hello")), "utf-8")
        .expect("text");

    let error = exchange(
        |client| transport(Some(client), false),
        email,
        None,
        (
            r#"{"Messages":[{"Status":"error","Errors":[{"ErrorMessage":"Invalid sender"}]}]}"#,
            200,
        ),
    )
    .sent
    .expect_err("an HttpTransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert!(error.message().contains("Invalid sender"));
}

#[test]
fn testBodiesEqualToZero() {
    let body = exchange(
        |client| transport(Some(client), false),
        zero_bodies(),
        None,
        ("{}", 200),
    )
    .body;

    assert_eq!("0", string_of(path(&body, "Messages.0.TextPart")));
    assert_eq!("0", string_of(path(&body, "Messages.0.HTMLPart")));
}
