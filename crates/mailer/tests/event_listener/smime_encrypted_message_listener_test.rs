//! Upstream: symfony/mailer Tests/EventListener/SmimeEncryptedMessageListenerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use rstest::rstest;
use symfony_mailer::event::MessageEvent;
use symfony_mailer::event_listener::{
    SmimeCertificateRepositoryInterface, SmimeEncryptedMessageListener,
};
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::Body;
use symfony_mime::{Email, Message};

use crate::event_listener::signing_support::{body_class, fixture, message};
use crate::support::{address, envelope};

const TEXT_PART: &str = "Symfony\\Component\\Mime\\Part\\TextPart";
const SMIME_PART: &str = "Symfony\\Component\\Mime\\Part\\SMimePart";

/// A stubbed repository: answers the calls in turn (the last answer
/// repeats).
struct Repository(Mutex<Vec<Option<String>>>);

impl Repository {
    fn new(answers: Vec<Option<String>>) -> Arc<Self> {
        Arc::new(Self(Mutex::new(answers)))
    }
}

impl SmimeCertificateRepositoryInterface for Repository {
    fn find_certificate_path_for(
        &self,
        _email: &str,
    ) -> symfony_mailer::exception::Result<Option<String>> {
        let mut answers = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(if answers.len() > 1 {
            answers.remove(0)
        } else {
            answers[0].clone()
        })
    }
}

fn two_recipients() -> EnvelopeRef {
    EnvelopeRef::new(
        Envelope::new(
            address("sender@example.com"),
            vec![address("r1@example.com"), address("r2@example.com")],
        )
        .expect("envelope"),
    )
}

#[test]
fn testSmimeMessageEncryptionProcess() {
    let listener =
        SmimeEncryptedMessageListener::new(Repository::new(vec![Some(fixture("sign.crt"))]), None);
    let message = message(true);
    let mut event = MessageEvent::new(
        message.clone(),
        envelope("sender@example.com", "r1@example.com"),
        "default",
        false,
    );

    listener.on_message(&mut event).expect("encrypted");
    assert!(!message.same(event.get_message()));
    assert_eq!(TEXT_PART, body_class(&message));
    assert_eq!(SMIME_PART, body_class(event.get_message()));
    assert_eq!(
        Some(false),
        event
            .get_message()
            .with_headers(|h| h.has("X-SMime-Encrypt"))
    );
}

#[test]
fn testMessageNotEncryptedWhenOneRecipientCertificateIsMissing() {
    let listener = SmimeEncryptedMessageListener::new(
        Repository::new(vec![Some(fixture("sign.crt")), None]),
        None,
    );
    let message = message(true);
    let mut event = MessageEvent::new(message.clone(), two_recipients(), "default", false);

    listener.on_message(&mut event).expect("not encrypted");
    assert!(message.same(event.get_message()));
    assert_eq!(TEXT_PART, body_class(&message));
    assert_eq!(TEXT_PART, body_class(event.get_message()));
}

#[test]
fn testMessageNotExplicitlyAskedForNonEncryption() {
    let listener =
        SmimeEncryptedMessageListener::new(Repository::new(vec![Some(fixture("sign.crt"))]), None);
    let message = message(false);
    let mut event = MessageEvent::new(message.clone(), two_recipients(), "default", false);

    listener.on_message(&mut event).expect("not encrypted");
    assert!(message.same(event.get_message()));
    assert_eq!(TEXT_PART, body_class(&message));
    assert_eq!(TEXT_PART, body_class(event.get_message()));
}

/// A listener whose repository has a certificate for each address.
fn listener() -> SmimeEncryptedMessageListener {
    SmimeEncryptedMessageListener::new(Repository::new(vec![Some(fixture("sign.crt"))]), None)
}

/// `(new Email())->from('sender@example.com')->to(...$to)->bcc(...$bcc)
/// ->text('hello')` with the `X-SMime-Encrypt` header.
fn email_to_encrypt(to: &[&str], bcc: &[&str]) -> Email {
    let mut email = Email::new(None, None);
    email.from(["sender@example.com"]).expect("from");
    email.to(to.iter().copied()).expect("to");
    email.bcc(bcc.iter().copied()).expect("bcc");
    email
        .text(Some(Body::from("hello")), "utf-8")
        .expect("text");
    email
        .get_headers_mut()
        .add_text_header("X-SMime-Encrypt", "true")
        .expect("header");
    email
}

fn assert_rejected(message: SharedMessage, envelope: EnvelopeRef, expected: &str) {
    let mut event = MessageEvent::new(message, envelope, "default", false);
    let error = listener().on_message(&mut event).expect_err("rejected");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\RuntimeException"));
    assert!(error.message().contains(expected), "{}", error.message());
}

#[rstest]
#[case::with_a_to_recipient(&["r1@example.com"], &["hidden@example.com"])]
#[case::with_another_blind_copy(&[], &["hidden@example.com", "r1@example.com"])]
#[case::with_a_blind_copy_to_the_sender(
    &["r1@example.com"],
    &["sender@example.com", "hidden@example.com"]
)]
fn testMessageWithABlindCopyAndOtherRecipientsIsRejected(
    #[case] to: &[&str],
    #[case] bcc: &[&str],
) {
    let message = SharedMessage::new(email_to_encrypt(to, bcc));
    let envelope = EnvelopeRef::new(Envelope::create(&message).expect("envelope"));

    assert_rejected(
        message,
        envelope,
        "Unable to encrypt the message for the Bcc recipient(s) \"hidden@example.com\"",
    );
}

#[test]
fn testMessageWithABlindCopyIsRejectedAfterItsBccHeaderWasRemoved() {
    let email = email_to_encrypt(&["r1@example.com"], &["hidden@example.com"]);
    let envelope =
        EnvelopeRef::new(Envelope::create(&SharedMessage::new(email.clone())).expect("envelope"));
    // DKIM signing prepares the headers and removes Bcc.
    let message = Message::new(
        Some(email.get_prepared_headers().expect("headers")),
        Some(email.get_body().expect("body")),
    );

    assert_rejected(
        SharedMessage::new(message),
        envelope,
        "\"hidden@example.com\"",
    );
}

#[test]
fn testMessageWithARecipientOfTheEnvelopeOnlyIsRejected() {
    let envelope = Envelope::new(
        address("sender@example.com"),
        vec![address("r1@example.com"), address("hidden@example.com")],
    )
    .expect("envelope");

    assert_rejected(
        SharedMessage::new(email_to_encrypt(&["r1@example.com"], &[])),
        EnvelopeRef::new(envelope),
        "\"hidden@example.com\"",
    );
}

#[rstest]
#[case::a_single_recipient(&[], &["hidden@example.com"])]
#[case::a_recipient_that_is_also_in_to(
    &["r1@example.com", "r2@example.com"],
    &["R2@example.com"]
)]
#[case::the_sender(&["r1@example.com"], &["sender@example.com"])]
fn testMessageWithABlindCopyThatIsNotDisclosedIsEncrypted(
    #[case] to: &[&str],
    #[case] bcc: &[&str],
) {
    let message = SharedMessage::new(email_to_encrypt(to, bcc));
    let envelope = EnvelopeRef::new(Envelope::create(&message).expect("envelope"));
    let mut event = MessageEvent::new(message, envelope, "default", false);

    listener().on_message(&mut event).expect("encrypted");

    assert_eq!(SMIME_PART, body_class(event.get_message()));
}
