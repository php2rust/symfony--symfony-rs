//! Upstream: symfony/mailer Tests/EventListener/PgpMimeSignedMessageListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::event_listener::PgpMimeSignedMessageListener;
use symfony_mime::Message;
use symfony_mime::part::{MultipartPart, Part, TextPart};

use crate::event_listener::signing_support::{
    body_class, envelope_to, has_header, message_with, pgp_signer, skipped_without_gpg,
};

const HEADER: &str = "X-Pgp-Sign";
const TEXT_PART: &str = "Symfony\\Component\\Mime\\Part\\TextPart";

#[test]
fn testPgpMimeMessageSigningProcess() {
    if skipped_without_gpg() {
        return;
    }
    let listener = PgpMimeSignedMessageListener::with_signer(Arc::new(pgp_signer()));
    let message = message_with("sender@example.com", &[(HEADER, "true")]);
    let mut event = MessageEvent::new(
        message.clone(),
        envelope_to("sender@example.com", &["r1@example.com"]),
        "default",
        false,
    );

    listener.on_message(&mut event).expect("signed");
    assert!(!message.same(event.get_message()));
    assert_eq!(TEXT_PART, body_class(&message));
    assert_eq!(
        "Symfony\\Component\\Mime\\Part\\Multipart\\PgpSignedPart",
        body_class(event.get_message())
    );
    assert!(!has_header(event.get_message(), HEADER));
}

#[test]
fn testMessageNotSignedWithoutHeader() {
    let listener = PgpMimeSignedMessageListener::with_signer(Arc::new(pgp_signer()));
    let message = message_with("sender@example.com", &[]);
    let mut event = MessageEvent::new(
        message.clone(),
        envelope_to("sender@example.com", &["r1@example.com"]),
        "default",
        false,
    );

    listener.on_message(&mut event).expect("not signed");
    assert!(message.same(event.get_message()));
    assert_eq!(TEXT_PART, body_class(&message));
}

#[test]
fn testCustomClosureIsUsedForSigning() {
    let listener = PgpMimeSignedMessageListener::new(Arc::new(|message| {
        let part = TextPart::new("custom-signed", None, "plain", None)?;
        let body = MultipartPart::mixed(vec![Part::from(part)]);
        Ok(Message::new(
            Some(message.get_headers().clone()),
            Some(Part::from(body)),
        ))
    }));
    let message = message_with("sender@example.com", &[(HEADER, "true")]);
    let mut event = MessageEvent::new(
        message.clone(),
        envelope_to("sender@example.com", &["r1@example.com"]),
        "default",
        false,
    );

    listener.on_message(&mut event).expect("signed");
    assert!(!message.same(event.get_message()));
    assert_eq!(
        "Symfony\\Component\\Mime\\Part\\Multipart\\MixedPart",
        body_class(event.get_message())
    );
}
