//! Port of Symfony\Component\Mailer\Bridge\Google\Tests\Transport\GmailApiTransportTest.php.
//!
//! Upstream: symfony/google-mailer Tests/Transport/GmailApiTransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_rustfony_google_mailer::TokenManager;
use php2rs_rustfony_google_mailer::transport::GmailApiTransport;
use rstest::rstest;
use symfony_mailer::test::api::{
    array, at, callback_client, envelope, get, json_response, strings_of,
};
use symfony_mailer::transport::TransportInterface as _;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

use crate::support::{PRIVATE_KEY, json, raw_message};

fn token_manager() -> TokenManager {
    TokenManager::new(
        "service@example.iam.gserviceaccount.com",
        PRIVATE_KEY,
        "user@example.com",
        callback_client(|_, _, _| json(r#"{"access_token": "ACCESSTOKEN", "expires_in": 3600}"#)),
    )
}

fn transport(user_email: &str, client: Option<SharedHttpClient>) -> GmailApiTransport {
    GmailApiTransport::new(token_manager(), user_email, client, None, None).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

/// `(new Email())->subject('Hello!')->to(Bob)->from(Fabien)`, without a body.
fn mail() -> Email {
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("bob@symfony.com", "Bob")]).expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail
}

/// [`mail`] with the text `Hello There!`.
fn hello() -> Email {
    let mut mail = mail();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    mail
}

/// Sends `mail`: the sent message and the decoded raw message of the
/// request.
fn send(mail: Email, envelope: Option<&EnvelopeRef>) -> (SentMessage, String) {
    let raw = Arc::new(Mutex::new(String::new()));
    let seen = Arc::clone(&raw);
    let client = callback_client(move |_, _, options| {
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = raw_message(options);
        json(r#"{"id": "msg-123"}"#)
    });

    let sent_message = transport("fabpot@symfony.com", Some(client))
        .send(&SharedMessage::new(mail), envelope)
        .expect("sent")
        .expect("a sent message");

    let raw = raw.lock().unwrap_or_else(PoisonError::into_inner).clone();
    (sent_message, raw)
}

#[rstest]
#[case::default(transport("user@example.com", None), "gmail+api://user@example.com")]
fn testToString(#[case] transport: GmailApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://gmail.googleapis.com/gmail/v1/users/fabpot@symfony.com/messages/send",
            url
        );
        let authorization = strings_of(get(at(options, "normalized_headers"), "authorization"));
        assert!(authorization[0].contains("Bearer ACCESSTOKEN"));

        // Decode the raw message and verify basic structure
        let raw_message = raw_message(options);
        for part in [
            "From: Fabien <fabpot@symfony.com>",
            "To: Bob <bob@symfony.com>",
            "Subject: Hello!",
            "Hello There!",
        ] {
            assert!(raw_message.contains(part), "{part}");
        }

        json(r#"{"id": "message-id-123", "threadId": "thread-id-456"}"#)
    });

    let sent_message = transport("fabpot@symfony.com", Some(client))
        .send(&SharedMessage::new(hello()), None)
        .expect("sent")
        .expect("a sent message");

    assert_eq!("message-id-123", sent_message.get_message_id());
}

#[test]
fn testSendWithCc() {
    let mut mail = hello();
    mail.cc([address("alice@symfony.com", "Alice")])
        .expect("cc");

    let (_, raw_message) = send(mail, None);

    assert!(raw_message.contains("Cc: Alice <alice@symfony.com>"));
}

#[test]
fn testSendWithBcc() {
    let mut mail = hello();
    mail.bcc([address("secret@symfony.com", "Secret")])
        .expect("bcc");

    let (_, raw_message) = send(mail, None);

    // the Gmail API takes the recipients from the raw message headers, honors
    // the "Bcc" header for delivery and strips it from the delivered message
    assert!(raw_message.contains("Bcc: "));
    assert!(raw_message.contains("secret@symfony.com"));
}

#[test]
fn testSendHtmlEmail() {
    let mut mail = mail();
    mail.html(Some(Body::from("<html>Hello World!</html>")), "utf-8")
        .expect("html");

    let (_, raw_message) = send(mail, None);

    assert!(raw_message.contains("Content-Type: text/html"));
    assert!(raw_message.contains("<html>Hello World!</html>"));
}

#[test]
fn testSendWithAttachment() {
    let mut mail = mail();
    mail.text(Some(Body::from("See attached file.")), "utf-8")
        .expect("text");
    mail.add_part(
        DataPart::new("file content", Some(b"test.txt"), Some("text/plain"), None).expect("part"),
    );

    let (_, raw_message) = send(mail, None);

    assert!(raw_message.contains("Content-Disposition: attachment"));
    assert!(raw_message.contains("filename=test.txt"));
}

#[test]
fn testNonSuccessCodeThrown() {
    let client = callback_client(|_, _, _| {
        json_response(&array(r#"{"error": {"message": "Quota exceeded"}}"#), 429)
    });

    let error = transport("fabpot@symfony.com", Some(client))
        .send(&SharedMessage::new(hello()), None)
        .expect_err("an HttpTransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert!(
        error
            .message()
            .starts_with("Unable to send email via Gmail API")
    );
}

#[test]
fn testCustomEnvelopeRecipientsAreDelivered() {
    let envelope = envelope(
        "fabpot@symfony.com",
        &["bob@symfony.com", "archive@symfony.com"],
    );

    let (_, raw_message) = send(hello(), Some(&envelope));

    assert!(raw_message.contains("To: Bob <bob@symfony.com>"));
    assert!(raw_message.contains("Bcc: "));
    assert!(raw_message.contains("archive@symfony.com"));
}

#[test]
fn testEnvelopeRecipientsReplaceTheHeaderOnes() {
    let mut mail = hello();
    mail.cc([address("boss@symfony.com", "Boss")]).expect("cc");

    let (_, raw_message) = send(
        mail,
        Some(&envelope("fabpot@symfony.com", &["staging@symfony.com"])),
    );

    assert!(!raw_message.contains("bob@symfony.com"));
    assert!(!raw_message.contains("boss@symfony.com"));
    assert!(raw_message.contains("Bcc: staging@symfony.com"));
}

#[test]
fn testTheSentMessageIdIsTheOneOfTheRawMessage() {
    let (sent_message, raw_message) = send(hello(), None);

    let message_id = |message: &str| {
        message
            .lines()
            .find_map(|line| line.strip_prefix("Message-ID: "))
            .map(|id| id.trim().to_owned())
            .expect("a Message-ID header")
    };
    let reported =
        String::from_utf8(sent_message.to_string().expect("the message")).expect("UTF-8");
    assert_eq!(message_id(&reported), message_id(&raw_message));
}
