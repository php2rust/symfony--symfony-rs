//! Upstream: symfony/mailer Tests/EventListener/PgpMimeEncryptedMessageListenerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::event_listener::pgp_mime_encrypted_message_listener::PgpEncrypterClosure;
use php2rs_rustfony_mailer::event_listener::{
    OnMissingKey, PgpMimeEncryptedMessageListener, PgpPublicKeyRepositoryInterface,
};
use php2rs_rustfony_mailer::{Error, SharedMessage};
use symfony_mime::Message;
use symfony_mime::crypto::{MessageRef, PgpEncrypter, PgpOptions};
use symfony_mime::part::{MultipartPart, Part, TextPart};

use crate::event_listener::signing_support::{
    body_class, envelope_to, has_header, message_with, missing_context, pgp_key, recipients,
    skipped_without_gpg, warning,
};
use crate::support::RecordingLogger;

const HEADER: &str = "X-Pgp-Encrypt";
const TEXT_PART: &str = "Symfony\\Component\\Mime\\Part\\TextPart";
const PGP_ENCRYPTED_PART: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\PgpEncryptedPart";
const KEY_NOT_FOUND: &str = "Symfony\\Component\\Mime\\Exception\\KeyNotFoundException";

/// A stubbed repository: the key for the addresses that it knows, or for
/// every address.
enum Repository {
    Of(&'static str),
    All,
    Nobody,
}

impl PgpPublicKeyRepositoryInterface for Repository {
    fn find_public_key_path_for(
        &self,
        email: &str,
    ) -> php2rs_rustfony_mailer::exception::Result<Option<String>> {
        let known = match self {
            Self::Of(address) => *address == email,
            Self::All => true,
            Self::Nobody => false,
        };
        Ok(known.then(|| pgp_key("public")))
    }
}

/// `$this->createEncrypter()->encrypt(...)`.
fn encrypter() -> PgpEncrypterClosure {
    PgpMimeEncryptedMessageListener::encrypter(Arc::new(PgpEncrypter::new(PgpOptions {
        timeout: Some(300.0),
        ..PgpOptions::default()
    })))
}

/// The message as an owned `Message`.
fn owned(message: MessageRef<'_>) -> Message {
    Message::new(
        Some(message.get_headers().clone()),
        message.get_body().expect("body"),
    )
}

/// `static fn (Message $m, array $keys) => $m`.
fn identity() -> PgpEncrypterClosure {
    Arc::new(|message, _| Ok(owned(message)))
}

fn listener(
    repository: Repository,
    encrypter: PgpEncrypterClosure,
    on_missing_key: OnMissingKey,
) -> PgpMimeEncryptedMessageListener {
    PgpMimeEncryptedMessageListener::new(
        Arc::new(repository),
        encrypter,
        on_missing_key,
        false,
        None,
    )
}

/// The event of a message from `sender@example.com` with the header.
fn event(header: &str, to: &[&str]) -> (SharedMessage, MessageEvent) {
    let message = message_with("sender@example.com", &[(HEADER, header)]);
    let event = MessageEvent::new(
        message.clone(),
        envelope_to("sender@example.com", to),
        "default",
        false,
    );
    (message, event)
}

fn key_not_found(listener: &PgpMimeEncryptedMessageListener, to: &[&str]) -> (Error, bool) {
    let (message, mut event) = event("true", to);
    let error = listener
        .on_message(&mut event)
        .expect_err("Expected a KeyNotFoundException.");
    assert!(error.is_a(KEY_NOT_FOUND), "{error}");
    (error, has_header(&message, HEADER))
}

#[test]
fn testPgpMessageEncryptionProcess() {
    if skipped_without_gpg() {
        return;
    }
    let listener = listener(
        Repository::Of("pgp@pulli.dev"),
        encrypter(),
        OnMissingKey::default(),
    );
    let (message, mut event) = event("true", &["pgp@pulli.dev"]);

    listener.on_message(&mut event).expect("encrypted");
    assert!(!message.same(event.get_message()));
    assert_eq!(TEXT_PART, body_class(&message));
    assert_eq!(PGP_ENCRYPTED_PART, body_class(event.get_message()));
    assert!(!has_header(event.get_message(), HEADER));
}

/// The addresses that the encrypter gets with a key for every address.
fn used_keys(encrypt_for_sender: bool) -> Vec<String> {
    let used_keys = Arc::new(Mutex::new(Vec::new()));
    let used = Arc::clone(&used_keys);
    let listener = PgpMimeEncryptedMessageListener::new(
        Arc::new(Repository::All),
        Arc::new(move |message, keys| {
            *used.lock().unwrap_or_else(PoisonError::into_inner) =
                keys.iter().map(|(email, _)| (*email).to_owned()).collect();
            Ok(owned(message))
        }),
        OnMissingKey::Fail,
        encrypt_for_sender,
        None,
    );
    let (_, mut event) = event("true", &["pgp@pulli.dev"]);

    listener.on_message(&mut event).expect("encrypted");
    assert!(!has_header(event.get_message(), HEADER));
    let used_keys = used_keys.lock().unwrap_or_else(PoisonError::into_inner);
    used_keys.clone()
}

#[test]
fn testPgpMessageEncryptionWithSenderKey() {
    assert_eq!(vec!["pgp@pulli.dev", "sender@example.com"], used_keys(true));
}

#[test]
fn testSenderKeyIsNotIncludedByDefault() {
    assert_eq!(vec!["pgp@pulli.dev"], used_keys(false));
}

#[test]
fn testExceptionThrownWhenRecipientKeyMissingByDefault() {
    let listener = listener(Repository::Nobody, encrypter(), OnMissingKey::default());

    let (error, _) = key_not_found(&listener, &["r1@example.com"]);
    assert_eq!(
        "No PGP public key found for recipient(s) \"r1@example.com\".",
        error.message()
    );
}

#[test]
fn testMessageStillEncryptedForRecipientsWithKeyWhenOnMissingKeyEncrypt() {
    if skipped_without_gpg() {
        return;
    }
    let logger = Arc::new(RecordingLogger::default());
    let listener = PgpMimeEncryptedMessageListener::new(
        Arc::new(Repository::Of("pgp@pulli.dev")),
        encrypter(),
        OnMissingKey::Encrypt,
        false,
        Some(logger.clone()),
    );
    let (message, mut event) = event("true", &["pgp@pulli.dev", "r2@example.com"]);

    listener.on_message(&mut event).expect("encrypted");
    assert!(!message.same(event.get_message()));
    assert_eq!(TEXT_PART, body_class(&message));
    assert_eq!(PGP_ENCRYPTED_PART, body_class(event.get_message()));
    assert_eq!(2, recipients(&event).len());
    assert_eq!(
        format!(
            "{:?}",
            missing_context("r2@example.com", "on_missing_key", "encrypt")
        ),
        format!("{:?}", warning(&logger).1)
    );
}

/// The two recipients of which one has a key: only that one stays.
fn assert_recipient_dropped(on_missing_key: OnMissingKey, header: &str) {
    let listener = listener(Repository::Of("pgp@pulli.dev"), encrypter(), on_missing_key);
    let (_, mut event) = event(header, &["pgp@pulli.dev", "r2@example.com"]);

    listener.on_message(&mut event).expect("encrypted");
    assert_eq!(PGP_ENCRYPTED_PART, body_class(event.get_message()));
    assert_eq!(vec!["pgp@pulli.dev"], recipients(&event));
}

#[test]
fn testRecipientsWithoutKeyAreDroppedFromEnvelopeWhenOnMissingKeySkip() {
    if skipped_without_gpg() {
        return;
    }
    assert_recipient_dropped(OnMissingKey::Skip, "true");
}

#[test]
fn testHeaderValueOverridesTheConfiguredOnMissingKey() {
    if skipped_without_gpg() {
        return;
    }
    assert_recipient_dropped(OnMissingKey::Fail, OnMissingKey::Skip.as_str());
}

#[test]
fn testExceptionWhenNoRecipientHasKeyAndOnMissingKeySkip() {
    key_not_found(
        &listener(Repository::Nobody, identity(), OnMissingKey::Skip),
        &["r1@example.com"],
    );
}

#[test]
fn testExceptionWhenNoRecipientHasKeyAndOnMissingKeyEncrypt() {
    let (error, _) = key_not_found(
        &listener(Repository::Nobody, identity(), OnMissingKey::Encrypt),
        &["r1@example.com"],
    );
    assert_eq!(
        "No PGP public key found for any recipient.",
        error.message()
    );
}

#[test]
fn testSenderKeyAloneDoesNotMakeTheMessageEncryptable() {
    let listener = PgpMimeEncryptedMessageListener::new(
        Arc::new(Repository::Of("sender@example.com")),
        identity(),
        OnMissingKey::Encrypt,
        true,
        None,
    );

    key_not_found(&listener, &["r1@example.com"]);
}

#[test]
fn testTheHeaderIsKeptWhenTheMessageIsNotSent() {
    let (_, has_header) = key_not_found(
        &listener(Repository::Nobody, identity(), OnMissingKey::default()),
        &["r1@example.com"],
    );
    assert!(has_header);
}

#[test]
fn testMessageNotExplicitlyAskedForNonEncryption() {
    let listener = listener(Repository::All, encrypter(), OnMissingKey::default());
    let message = message_with("sender@example.com", &[]);
    let mut event = MessageEvent::new(
        message.clone(),
        envelope_to("sender@example.com", &["pgp@pulli.dev", "r2@example.com"]),
        "default",
        false,
    );

    listener.on_message(&mut event).expect("not encrypted");
    assert!(message.same(event.get_message()));
    assert_eq!(TEXT_PART, body_class(&message));
}

#[test]
fn testCustomClosureIsUsedForEncryption() {
    let listener = listener(
        Repository::All,
        Arc::new(|message, _| {
            let part = TextPart::new("custom-encrypted", None, "plain", None)?;
            let body = MultipartPart::mixed(vec![Part::from(part)]);
            Ok(Message::new(
                Some(message.get_headers().clone()),
                Some(Part::from(body)),
            ))
        }),
        OnMissingKey::default(),
    );
    let (message, mut event) = event("true", &["pgp@pulli.dev"]);

    listener.on_message(&mut event).expect("encrypted");
    assert!(!message.same(event.get_message()));
    assert_eq!(
        "Symfony\\Component\\Mime\\Part\\Multipart\\MixedPart",
        body_class(event.get_message())
    );
}
