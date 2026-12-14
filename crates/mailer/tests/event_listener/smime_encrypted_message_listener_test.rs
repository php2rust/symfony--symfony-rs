//! Upstream: symfony/mailer Tests/EventListener/SmimeEncryptedMessageListenerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use symfony_mailer::event::MessageEvent;
use symfony_mailer::event_listener::{
    SmimeCertificateRepositoryInterface, SmimeEncryptedMessageListener,
};
use symfony_mailer::{Envelope, EnvelopeRef};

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
    fn find_certificate_path_for(&self, _email: &str) -> Option<String> {
        let mut answers = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if answers.len() > 1 {
            answers.remove(0)
        } else {
            answers[0].clone()
        }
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
