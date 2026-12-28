//! Upstream: symfony/mailer Tests/EventListener/SmimeEncryptedMessageListenerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::event_listener::{
    DkimSignedMessageListener, OnMissingCertificate, SmimeCertificateRepositoryInterface,
    SmimeEncryptedMessageListener, SmimeSignedMessageListener,
};
use php2rs_rustfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use rstest::rstest;
use symfony_deprecation_contracts::collect;
use symfony_mime::part::Body;
use symfony_mime::{Email, Message};

use crate::event_listener::signing_support::{
    body_class, envelope_to, fixture, has_header, message, message_with, missing_context,
    recipients, warning,
};
use crate::support::{RecordingLogger, address, envelope};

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
    ) -> php2rs_rustfony_mailer::exception::Result<Option<String>> {
        let mut answers = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(if answers.len() > 1 {
            answers.remove(0)
        } else {
            answers[0].clone()
        })
    }
}

/// `new SmimeEncryptedMessageListener($repository)`.
fn default_listener(
    repository: Arc<dyn SmimeCertificateRepositoryInterface>,
) -> SmimeEncryptedMessageListener {
    listener_with(repository, OnMissingCertificate::default())
}

/// `new SmimeEncryptedMessageListener($repository, null, $mode)`.
fn listener_with(
    repository: Arc<dyn SmimeCertificateRepositoryInterface>,
    mode: OnMissingCertificate,
) -> SmimeEncryptedMessageListener {
    SmimeEncryptedMessageListener::new(repository, None, mode, false, None)
}

/// A stubbed repository with a certificate for the address only.
struct Only(&'static str);

impl SmimeCertificateRepositoryInterface for Only {
    fn find_certificate_path_for(
        &self,
        email: &str,
    ) -> php2rs_rustfony_mailer::exception::Result<Option<String>> {
        Ok((email == self.0).then(|| fixture("sign.crt")))
    }
}

/// An anonymous repository that records the addresses it is asked for.
#[derive(Default)]
struct Queried(Mutex<Vec<String>>);

impl SmimeCertificateRepositoryInterface for Queried {
    fn find_certificate_path_for(
        &self,
        email: &str,
    ) -> php2rs_rustfony_mailer::exception::Result<Option<String>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(email.to_owned());
        Ok(Some(fixture("sign.crt")))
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
    let listener = default_listener(Repository::new(vec![Some(fixture("sign.crt"))]));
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
    let listener = default_listener(Repository::new(vec![Some(fixture("sign.crt")), None]));
    let message = message(true);
    let mut event = MessageEvent::new(message.clone(), two_recipients(), "default", false);

    let (result, deprecations) = collect(|| listener.on_message(&mut event));
    result.expect("not encrypted");
    assert_eq!(
        vec![
            "Since symfony/mailer 8.2: Sending an S/MIME message unencrypted because a recipient has no certificate is deprecated and will throw in 9.0; set the \"on_missing_certificate\" option (or the \"X-SMime-Encrypt\" header) to \"fail\", \"encrypt\" or \"skip\"."
        ],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect::<Vec<_>>()
    );
    assert!(message.same(event.get_message()));
    assert_eq!(TEXT_PART, body_class(&message));
    assert_eq!(TEXT_PART, body_class(event.get_message()));
}

#[test]
fn testMessageNotExplicitlyAskedForNonEncryption() {
    let listener = default_listener(Repository::new(vec![Some(fixture("sign.crt"))]));
    let message = message(false);
    let mut event = MessageEvent::new(message.clone(), two_recipients(), "default", false);

    listener.on_message(&mut event).expect("not encrypted");
    assert!(message.same(event.get_message()));
    assert_eq!(TEXT_PART, body_class(&message));
    assert_eq!(TEXT_PART, body_class(event.get_message()));
}

/// `$listener->onMessage()` for a message to the recipients: the
/// `RuntimeException`, and whether the message still has its header.
fn runtime_exception(
    listener: &SmimeEncryptedMessageListener,
    header: &str,
    to: &[&str],
) -> (String, bool) {
    let message = message_with("sender@example.com", &[(HEADER, header)]);
    let mut event = MessageEvent::new(
        message.clone(),
        envelope_to("sender@example.com", to),
        "default",
        false,
    );
    let error = listener
        .on_message(&mut event)
        .expect_err("An exception should have been thrown.");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\RuntimeException"));
    (error.message().to_owned(), has_header(&message, HEADER))
}

const HEADER: &str = "X-SMime-Encrypt";
const BOTH: &[&str] = &["r1@example.com", "r2@example.com"];
const NOBODY: &str = "No S/MIME certificate found for any recipient.";

#[test]
fn testFailModeThrowsWhenARecipientHasNoCertificate() {
    let listener = listener_with(Arc::new(Only("r1@example.com")), OnMissingCertificate::Fail);

    assert_eq!(
        "No S/MIME certificate found for recipient(s) \"r2@example.com\".",
        runtime_exception(&listener, "true", BOTH).0
    );
}

/// `r1@example.com`, who has a certificate, and `r2@example.com` get a
/// message, both in `To`.
fn message_to_both(listener: &SmimeEncryptedMessageListener) -> MessageEvent {
    let message = message_with("sender@example.com", &[(HEADER, "true")]);
    message
        .with_headers_mut(|headers| {
            headers
                .add_mailbox_list_header("To", BOTH.iter().copied())
                .map(|_| ())
        })
        .expect("a Message")
        .expect("header");
    let mut event = MessageEvent::new(message, two_recipients(), "default", false);

    listener.on_message(&mut event).expect("encrypted");
    assert_eq!(SMIME_PART, body_class(event.get_message()));
    event
}

#[test]
fn testEncryptModeEncryptsForRecipientsWithCertificate() {
    let listener = listener_with(
        Arc::new(Only("r1@example.com")),
        OnMissingCertificate::Encrypt,
    );

    assert_eq!(BOTH, recipients(&message_to_both(&listener)));
}

#[test]
fn testSkipModeDropsRecipientsWithoutCertificate() {
    let listener = listener_with(Arc::new(Only("r1@example.com")), OnMissingCertificate::Skip);
    let mut event = MessageEvent::new(message(true), two_recipients(), "default", false);

    listener.on_message(&mut event).expect("encrypted");
    assert_eq!(SMIME_PART, body_class(event.get_message()));
    assert_eq!(vec!["r1@example.com"], recipients(&event));
}

#[test]
fn testHeaderValueOverridesTheDefaultBehavior() {
    runtime_exception(
        &default_listener(Arc::new(Only("r1@example.com"))),
        OnMissingCertificate::Fail.as_str(),
        BOTH,
    );
}

#[test]
fn testEncryptModeThrowsWhenNoRecipientHasCertificate() {
    let listener = listener_with(Repository::new(vec![None]), OnMissingCertificate::Encrypt);

    assert_eq!(NOBODY, runtime_exception(&listener, "true", BOTH).0);
}

#[test]
fn testSkipModeThrowsWhenNoRecipientHasCertificate() {
    let listener = listener_with(Repository::new(vec![None]), OnMissingCertificate::Skip);

    assert_eq!(
        NOBODY,
        runtime_exception(&listener, "true", &["r1@example.com"]).0
    );
}

/// The addresses that the listener asks a certificate for.
fn queried(encrypt_for_sender: bool) -> Vec<String> {
    let repository = Arc::new(Queried::default());
    let listener = SmimeEncryptedMessageListener::new(
        repository.clone(),
        None,
        OnMissingCertificate::default(),
        encrypt_for_sender,
        None,
    );
    let mut event = MessageEvent::new(
        message(true),
        envelope("sender@example.com", "r1@example.com"),
        "default",
        false,
    );

    listener.on_message(&mut event).expect("encrypted");
    assert_eq!(SMIME_PART, body_class(event.get_message()));
    let queried = repository.0.lock().unwrap_or_else(PoisonError::into_inner);
    queried.clone()
}

#[test]
fn testSenderCertificateIsIncludedWhenAvailable() {
    assert_eq!(vec!["r1@example.com", "sender@example.com"], queried(true));
}

#[test]
fn testSenderCertificateIsNotIncludedByDefault() {
    assert_eq!(vec!["r1@example.com"], queried(false));
}

#[test]
fn testTheHeaderIsKeptWhenTheMessageIsNotSent() {
    let listener = listener_with(Repository::new(vec![None]), OnMissingCertificate::Fail);

    assert!(
        runtime_exception(&listener, "true", &["r1@example.com"]).1,
        "The message must not be mutated when it is not sent."
    );
}

#[test]
fn testHeaderCannotDowngradeToSendUnencrypted() {
    let listener = listener_with(Arc::new(Only("r1@example.com")), OnMissingCertificate::Fail);

    runtime_exception(&listener, "send_unencrypted", BOTH);
}

#[test]
fn testMissingRecipientsAreLogged() {
    let logger = Arc::new(RecordingLogger::default());
    let listener = SmimeEncryptedMessageListener::new(
        Arc::new(Only("r1@example.com")),
        None,
        OnMissingCertificate::Encrypt,
        false,
        Some(logger.clone()),
    );
    message_to_both(&listener);

    let (message, context) = warning(&logger);
    assert_eq!("Some recipients have no S/MIME certificate.", message);
    assert_eq!(
        format!(
            "{:?}",
            missing_context("r2@example.com", "on_missing_certificate", "encrypt")
        ),
        format!("{context:?}")
    );
}

#[test]
fn testEncryptionRunsAfterSigning() {
    const {
        assert!(SmimeSignedMessageListener::PRIORITY > SmimeEncryptedMessageListener::PRIORITY);
        assert!(SmimeEncryptedMessageListener::PRIORITY > DkimSignedMessageListener::PRIORITY);
    }
}

/// The event of a message to `r1@example.com`, with a blind copy to
/// `hidden@example.com`; only `known` has a certificate.
fn send_with_blind_copy(
    known: &'static str,
    mode: OnMissingCertificate,
) -> php2rs_rustfony_mailer::exception::Result<MessageEvent> {
    let message = SharedMessage::new(email_to_encrypt(
        &["r1@example.com"],
        &["hidden@example.com"],
    ));
    let envelope = EnvelopeRef::new(Envelope::create(&message).expect("envelope"));
    let mut event = MessageEvent::new(message, envelope, "default", false);
    listener_with(Arc::new(Only(known)), mode).on_message(&mut event)?;
    Ok(event)
}

#[test]
fn testEncryptModeEncryptsWhenTheBlindCopyHasNoCertificate() {
    let event =
        send_with_blind_copy("r1@example.com", OnMissingCertificate::Encrypt).expect("encrypted");

    assert_eq!(SMIME_PART, body_class(event.get_message()));
}

#[test]
fn testEncryptModeRejectsABlindCopyThatIsTheOnlyRecipientWithACertificate() {
    let error = send_with_blind_copy("hidden@example.com", OnMissingCertificate::Encrypt)
        .expect_err("rejected");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\RuntimeException"));
    assert!(error.message().contains("\"hidden@example.com\""));
}

#[test]
fn testSkipModeEncryptsForABlindCopyThatIsTheOnlyRecipientLeft() {
    let event =
        send_with_blind_copy("hidden@example.com", OnMissingCertificate::Skip).expect("encrypted");

    assert_eq!(SMIME_PART, body_class(event.get_message()));
    assert_eq!(vec!["hidden@example.com"], recipients(&event));
}

/// A listener whose repository has a certificate for each address.
fn listener() -> SmimeEncryptedMessageListener {
    default_listener(Repository::new(vec![Some(fixture("sign.crt"))]))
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
