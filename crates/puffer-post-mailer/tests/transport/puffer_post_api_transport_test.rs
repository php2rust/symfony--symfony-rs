//! Port of Symfony\Component\Mailer\Bridge\PufferPost\Tests\Transport\PufferPostApiTransportTest.php.
//!
//! Upstream: symfony/puffer-post-mailer Tests/Transport/PufferPostApiTransportTest.php

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_puffer_post_mailer::transport::PufferPostApiTransport;
use rstest::rstest;
use symfony_mailer::test::api::{
    Exchange, array, envelope, exchange, has_key, mail, path, string_of, strings_of, template_email,
};
use symfony_mailer::transport::TransportInterface as _;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

const ACCEPTED: (&str, i64) = (
    r#"{"data":[{"index":0,"status":"accepted","id":"msg_1"}]}"#,
    200,
);

const TWO_ACCEPTED: (&str, i64) = (
    r#"{"data":[{"index":0,"status":"accepted","id":"msg_1"},{"index":1,"status":"accepted","id":"msg_2"}]}"#,
    200,
);

fn transport(client: Option<SharedHttpClient>) -> PufferPostApiTransport {
    PufferPostApiTransport::new("KEY", client, None, None).expect("transport")
}

fn exchange_with(
    email: Email,
    envelope: Option<&symfony_mailer::EnvelopeRef>,
    response: (&str, i64),
) -> Exchange {
    exchange(|client| transport(Some(client)), email, envelope, response)
}

fn send(email: Email) -> Exchange {
    let sent = exchange_with(email, None, ACCEPTED);
    assert!(sent.sent.is_ok());
    sent
}

/// `->subject('Hello!')->text('Hello There!')`.
fn hello(mut email: Email) -> Email {
    email
        .subject("Hello!")
        .expect("subject")
        .text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    email
}

fn email() -> Email {
    hello(mail("foo@example.com", &["bar@example.com"]))
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

fn messages(sent: &Exchange) -> Vec<&Value> {
    match path(&sent.body, "messages") {
        Value::Array(messages) => messages.values().collect(),
        _ => Vec::new(),
    }
}

/// `$body['messages'][0]`.
fn first(sent: &Exchange) -> &Value {
    path(&sent.body, "messages.0")
}

/// `array_column($messages, 'to')`.
fn to(sent: &Exchange) -> Vec<String> {
    messages(sent)
        .into_iter()
        .map(|message| string_of(path(message, "to")))
        .collect()
}

#[rstest]
#[case::default(transport(None), "pufferpost+api://pufferpost.com")]
#[case::host(transport(None).set_host(Some("example.com")), "pufferpost+api://example.com")]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "pufferpost+api://example.com:99"
)]
fn testToString(#[case] transport: PufferPostApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let mut email = email();
    email
        .from([address("foo@example.com", "Ms. Foo Bar")])
        .expect("from")
        .to([address("bar@example.com", "Mr. Recipient")])
        .expect("to")
        .cc(["cc@example.com"])
        .expect("cc")
        .bcc(["baz@example.com"])
        .expect("bcc")
        .reply_to([address("reply@example.com", "Ms. Reply")])
        .expect("reply-to")
        .html(Some(Body::from("<p>Hello There!</p>")), "utf-8")
        .expect("html");

    let sent = exchange_with(
        email,
        None,
        (
            r#"{"data":[{"index":0,"status":"accepted","id":"msg_foobar"}]}"#,
            200,
        ),
    );

    assert_eq!("POST", sent.method);
    assert_eq!("https://pufferpost.com/api/v1/messages/batch", sent.url);
    assert!(
        sent.headers()
            .contains(&"Authorization: Bearer KEY".to_owned())
    );
    assert_eq!(1, messages(&sent).len());
    let string = |key| string_of(path(first(&sent), key));
    let strings = |key| strings_of(path(first(&sent), key));
    assert_eq!("\"Ms. Foo Bar\" <foo@example.com>", string("from"));
    assert_eq!("\"Mr. Recipient\" <bar@example.com>", string("to"));
    assert_eq!(vec!["cc@example.com"], strings("cc"));
    assert_eq!(vec!["baz@example.com"], strings("bcc"));
    assert_eq!("\"Ms. Reply\" <reply@example.com>", string("replyTo"));
    assert_eq!("Hello!", string("subject"));
    assert_eq!("Hello There!", string("text"));
    assert_eq!("<p>Hello There!</p>", string("html"));
    assert_eq!("msg_foobar", sent.message_id());
}

#[test]
fn testKeepsDisplayNamesOnEveryAddress() {
    let mut email = email();
    email
        .from([address("foo@example.com", "Foo Bar")])
        .expect("from")
        .to([address("bar@example.com", "Recipient")])
        .expect("to")
        .cc([address("cc@example.com", "Copy")])
        .expect("cc")
        .bcc([address("bcc@example.com", "Blind")])
        .expect("bcc")
        .reply_to([address("reply@example.com", "Reply")])
        .expect("reply-to");

    let sent = send(email);

    for (key, expected) in [
        ("from", "\"Foo Bar\" <foo@example.com>"),
        ("to", "\"Recipient\" <bar@example.com>"),
        ("cc.0", "\"Copy\" <cc@example.com>"),
        ("bcc.0", "\"Blind\" <bcc@example.com>"),
        ("replyTo", "\"Reply\" <reply@example.com>"),
    ] {
        assert_eq!(expected, string_of(path(first(&sent), key)));
    }
}

#[test]
fn testSendFansOutOverEveryToRecipient() {
    let mut email = hello(mail(
        "foo@example.com",
        &["one@example.com", "two@example.com"],
    ));
    email.cc(["cc@example.com"]).expect("cc");

    let sent = exchange_with(email, None, TWO_ACCEPTED);

    assert!(sent.sent.is_ok());
    assert_eq!(vec!["one@example.com", "two@example.com"], to(&sent));
    // Cc rides on the first message only: each item is an independent email,
    // so repeating it would deliver a copy per recipient.
    assert_eq!(vec!["cc@example.com"], strings_of(path(first(&sent), "cc")));
    assert!(!has_key(messages(&sent)[1], "cc"));
}

#[test]
fn testKeepsCopyRecipientsWhenTheFirstToRecipientIsAlsoACopyRecipient() {
    // the same object is in To and in Bcc
    let boss = Address::new("boss@example.com", "").expect("an address");
    let address = |address: &str| Address::new(address, "").expect("an address");
    let mut email = hello(mail("foo@example.com", &[]));
    email
        .to([boss.clone(), address("team@example.com")])
        .expect("to");
    email
        .bcc([boss, address("audit@example.com")])
        .expect("bcc");

    let sent = send(email);

    assert_eq!(vec!["team@example.com"], to(&sent));
    assert_eq!(
        vec!["boss@example.com", "audit@example.com"],
        strings_of(path(first(&sent), "bcc"))
    );
}

#[test]
fn testHonoursAnEnvelopeThatRedirectsAwayFromTheHeaders() {
    // framework.mailer.envelope.recipients rewrites the envelope and not the
    // headers, so a staging redirect must win over the To header or real
    // customers receive the mail.
    let email = hello(mail(
        "foo@example.com",
        &["customer1@example.com", "customer2@example.com"],
    ));

    let sent = exchange_with(
        email,
        Some(&envelope("foo@example.com", &["dev@example.com"])),
        ACCEPTED,
    );

    assert!(sent.sent.is_ok());
    assert_eq!(vec!["dev@example.com"], to(&sent));
}

#[test]
fn testSendsABccOnlyMessageOncePerRecipient() {
    // No To header at all: every envelope recipient becomes its own message,
    // and Bcc is not repeated onto each one.
    let mut email = hello(mail("foo@example.com", &[]));
    email.bcc(["x@example.com", "y@example.com"]).expect("bcc");

    let sent = exchange_with(email, None, TWO_ACCEPTED);

    assert!(sent.sent.is_ok());
    assert_eq!(vec!["x@example.com", "y@example.com"], to(&sent));
    assert!(
        !messages(&sent)
            .iter()
            .any(|message| has_key(message, "bcc"))
    );
}

#[test]
fn testSendsACcOnlyMessageOncePerRecipient() {
    let mut email = hello(mail("foo@example.com", &[]));
    email
        .cc(["cc1@example.com", "cc2@example.com"])
        .expect("cc");

    let sent = exchange_with(email, None, TWO_ACCEPTED);

    assert!(sent.sent.is_ok());
    assert_eq!(vec!["cc1@example.com", "cc2@example.com"], to(&sent));
    assert!(!has_key(first(&sent), "cc"));
}

#[test]
fn testDropsCopyRecipientsTheEnvelopeNoLongerCarries() {
    // A redirected envelope must not keep mailing the original Cc.
    let mut email = hello(mail("foo@example.com", &["customer@example.com"]));
    email.cc(["cc@example.com"]).expect("cc");

    let sent = exchange_with(
        email,
        Some(&envelope("foo@example.com", &["dev@example.com"])),
        ACCEPTED,
    );

    assert!(sent.sent.is_ok());
    assert_eq!(vec!["dev@example.com"], to(&sent));
    assert!(!has_key(first(&sent), "cc"));
}

#[test]
fn testSendsAStoredTemplateInsteadOfTheBody() {
    let mut email = template_email("tpl_welcome", r#"{"name":"Jane"}"#);
    email
        .from(["foo@example.com"])
        .expect("from")
        .to(["bar@example.com"])
        .expect("to");

    let sent = send(email);

    let message = first(&sent);
    assert_eq!("tpl_welcome", string_of(path(message, "templateId")));
    assert_eq!(&array(r#"{"name":"Jane"}"#), path(message, "data"));
    // The API refuses a message carrying both a template and inline content.
    for key in ["subject", "html", "text", "headers"] {
        assert!(!has_key(message, key), "{key}");
    }
}

#[test]
fn testSendsTheRemainingProviderOptions() {
    let mut email = email();
    for (name, value) in [
        ("X-PufferPost-Metadata", r#"{"order_id":"o_9"}"#),
        ("X-PufferPost-Unsubscribe-Group", "receipts"),
        ("X-PufferPost-Locale", "nl"),
        ("X-PufferPost-Timezone", "Europe/Amsterdam"),
    ] {
        email
            .get_headers_mut()
            .add_text_header(name, value)
            .expect("header");
    }

    let sent = send(email);

    let message = first(&sent);
    assert_eq!(&array(r#"{"order_id":"o_9"}"#), path(message, "metadata"));
    assert_eq!("receipts", string_of(path(message, "unsubscribeGroup")));
    assert_eq!("nl", string_of(path(message, "locale")));
    assert_eq!("Europe/Amsterdam", string_of(path(message, "timezone")));
}

const EMPTY: (&str, i64) = (r#"{"data":[]}"#, 200);

#[test]
fn testRejectsMalformedMetadata() {
    let mut email = email();
    email
        .get_headers_mut()
        .add_text_header("X-PufferPost-Metadata", "not json")
        .expect("header");

    let error = exchange_with(email, None, EMPTY)
        .sent
        .expect_err("a TransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(error.message().contains("must contain a JSON object"));
}

#[test]
fn testRejectsASubjectAlongsideATemplate() {
    let mut email = template_email("tpl_welcome", "{}");
    email
        .from(["foo@example.com"])
        .expect("from")
        .to(["bar@example.com"])
        .expect("to")
        .subject("overridden")
        .expect("subject");

    let error = exchange_with(email, None, EMPTY)
        .sent
        .expect_err("an InvalidArgumentException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
    assert!(
        error
            .message()
            .contains("does not support overriding the subject of a template")
    );
}

#[test]
fn testAcceptsAnEmailRenderedFromARemoteTemplate() {
    // AbstractTransport refuses a RemoteTemplateEmail unless the transport
    // declares support.
    assert!(
        transport(None)
            .abstract_transport()
            .is_some_and(symfony_mailer::transport::AbstractTransport::supports_remote_templates)
    );
}

#[test]
fn testSendWithAttachment() {
    let mut email = email();
    email
        .attach("body", Some(b"attachment.txt"), Some("text/plain"))
        .expect("attach");

    let sent = send(email);

    let string = |key| string_of(path(first(&sent), key));
    assert_eq!("attachment.txt", string("attachments.0.filename"));
    assert_eq!("text/plain", string("attachments.0.contentType"));
    assert_eq!("Ym9keQ==", string("attachments.0.content"));
}

#[test]
fn testSendWithInlineAttachmentThrows() {
    let mut email = email();
    let mut part = DataPart::new("body", Some(b"logo.png"), Some("image/png"), None).expect("part");
    part.as_inline();
    email.add_part(part);

    let error = exchange_with(email, None, EMPTY)
        .sent
        .expect_err("a TransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(
        error
            .message()
            .contains("PufferPost does not support inline (cid-embedded) attachments")
    );
}

#[test]
fn testKeepsOnlyTheFirstReplyToAddress() {
    let mut email = email();
    email
        .reply_to(["a@example.com", "b@example.com"])
        .expect("reply-to");

    let sent = send(email);

    // The headers map is allow-listed to X- names, so extra reply-to addresses
    // cannot be smuggled through it; the first is used.
    assert_eq!("a@example.com", string_of(path(first(&sent), "replyTo")));
    assert!(!has_key(first(&sent), "headers"));
}

#[test]
fn testSendWithCustomHeader() {
    let mut email = email();
    email
        .get_headers_mut()
        .add_text_header("X-Campaign", "welcome")
        .expect("header")
        .add_text_header("In-Reply-To", "<prev@example.com>")
        .expect("header");

    let sent = send(email);

    // Only X- names are forwarded; anything else the API would refuse.
    let Value::Array(headers) = path(first(&sent), "headers") else {
        panic!("headers");
    };
    assert_eq!(1, headers.len());
    assert_eq!(
        Some(&Value::from("welcome")),
        headers.get(&Key::from("X-Campaign"))
    );
}

#[test]
fn testSendWithCustomEnvelopeSender() {
    let sent = exchange_with(
        email(),
        Some(&envelope("sender@example.com", &["bar@example.com"])),
        ACCEPTED,
    );

    assert!(sent.sent.is_ok());
    // The From header is the visible sender the API verifies, not the envelope
    // sender.
    assert_eq!("foo@example.com", string_of(path(first(&sent), "from")));
    assert_eq!("bar@example.com", string_of(path(first(&sent), "to")));
}

#[track_caller]
fn assert_refused(response: (&str, i64), message: &str) {
    let error = exchange_with(email(), None, response)
        .sent
        .expect_err("an HttpTransportException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert_eq!(message, error.message());
}

#[test]
fn testSendThrowsForErrorResponse() {
    assert_refused(
        (
            r#"{"error":{"code":"sending_paused","message":"Sending is paused for this workspace."}}"#,
            403,
        ),
        "Unable to send an email: Sending is paused for this workspace. (code 403).",
    );
}

#[test]
fn testSendThrowsWhenABatchItemIsRejected() {
    // A batch answers 200 even when a message is refused, so the rejection
    // must still surface.
    assert_refused(
        (
            r#"{"data":[{"index":0,"status":"error","error":{"code":"recipient_suppressed","message":"The recipient is suppressed."}}]}"#,
            200,
        ),
        "Unable to send an email: The recipient is suppressed. (code 200).",
    );
}
