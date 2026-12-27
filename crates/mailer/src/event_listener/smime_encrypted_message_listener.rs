//! Port of Symfony\Component\Mailer\EventListener\SmimeEncryptedMessageListener.php:
//! encrypts the messages that ask for it (`X-SMime-Encrypt`) with the
//! certificates of their recipients.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/SmimeEncryptedMessageListener.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;
use symfony_mime::Address;
use symfony_mime::crypto::SMimeEncrypter;
use symfony_mime::header::{Header, Headers};

use crate::event::MessageEvent;
use crate::event_listener::signing::{
    Recipients, email_of, encryption_header, message_ref, missing_context, quoted, remove_header,
};
use crate::event_listener::smime_certificate_repository_interface::SmimeCertificateRepositoryInterface;
use crate::event_listener::{message_event, throwable};
use crate::exception::{Class, Error, Result};
use crate::shared::SharedMessage;

const CLASS: &str = "Symfony\\Component\\Mailer\\EventListener\\SmimeEncryptedMessageListener";

/// The header that asks for the encryption.
const HEADER: &str = "X-SMime-Encrypt";

/// What the listener does when a recipient has no
/// certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnMissingCertificate {
    /// `ON_MISSING_CERTIFICATE_SEND_UNENCRYPTED`: send the message without
    /// encryption. This is the default; its use is deprecated since
    /// Symfony 8.2.
    #[default]
    SendUnencrypted,
    /// `ON_MISSING_CERTIFICATE_FAIL`: a `RuntimeException`.
    Fail,
    /// `ON_MISSING_CERTIFICATE_ENCRYPT`: encrypt for the recipients that
    /// have a certificate; the others get a message that they cannot read.
    Encrypt,
    /// `ON_MISSING_CERTIFICATE_SKIP`: encrypt for the recipients that have
    /// a certificate, and take the others out of the envelope.
    Skip,
}

impl OnMissingCertificate {
    /// The value of the PHP constant.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SendUnencrypted => "send_unencrypted",
            Self::Fail => "fail",
            Self::Encrypt => "encrypt",
            Self::Skip => "skip",
        }
    }
}

/// `final class SmimeEncryptedMessageListener implements
/// EventSubscriberInterface`.
#[derive(Clone)]
pub struct SmimeEncryptedMessageListener {
    smime_repository: Arc<dyn SmimeCertificateRepositoryInterface>,
    cipher: Option<i64>,
    on_missing_certificate: OnMissingCertificate,
    encrypt_for_sender: bool,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl std::fmt::Debug for SmimeEncryptedMessageListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmimeEncryptedMessageListener")
            .field("cipher", &self.cipher)
            .field("on_missing_certificate", &self.on_missing_certificate)
            .field("encrypt_for_sender", &self.encrypt_for_sender)
            .finish_non_exhaustive()
    }
}

impl SmimeEncryptedMessageListener {
    /// `SmimeEncryptedMessageListener::class`.
    pub const CLASS: &'static str = CLASS;
    /// `SmimeEncryptedMessageListener::PRIORITY`.
    pub const PRIORITY: i64 = -200;

    /// `new SmimeEncryptedMessageListener($smimeRepository, $cipher,
    /// $onMissingCertificate, $encryptForSender, $logger)`.
    pub fn new(
        smime_repository: Arc<dyn SmimeCertificateRepositoryInterface>,
        cipher: Option<i64>,
        on_missing_certificate: OnMissingCertificate,
        encrypt_for_sender: bool,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            smime_repository,
            cipher,
            on_missing_certificate,
            encrypt_for_sender,
            logger,
        }
    }

    /// `resolveOnMissingCertificate($headerValue)`: a header cannot ask for
    /// `send_unencrypted`.
    fn resolve_on_missing_certificate(&self, header_value: &str) -> OnMissingCertificate {
        [
            OnMissingCertificate::Fail,
            OnMissingCertificate::Encrypt,
            OnMissingCertificate::Skip,
        ]
        .into_iter()
        .find(|value| value.as_str() == header_value)
        .unwrap_or(self.on_missing_certificate)
    }

    /// What the listener does for the recipients without a certificate:
    /// whether it goes on with the encryption.
    fn handle_missing(
        &self,
        event: &MessageEvent,
        recipients: &mut Recipients,
        on_missing_certificate: OnMissingCertificate,
    ) -> Result<bool> {
        if on_missing_certificate == OnMissingCertificate::Fail {
            return Err(runtime(format!(
                "No S/MIME certificate found for recipient(s) {}.",
                quoted(&recipients.missing)
            )));
        }
        if let Some(logger) = &self.logger {
            logger.warning(
                "Some recipients have no S/MIME certificate.",
                missing_context(
                    &recipients.missing,
                    "on_missing_certificate",
                    on_missing_certificate.as_str(),
                ),
            );
        }
        if on_missing_certificate == OnMissingCertificate::SendUnencrypted {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/mailer",
                b"8.2",
                b"Sending an S/MIME message unencrypted because a recipient has no certificate is deprecated and will throw in 9.0; set the \"on_missing_certificate\" option (or the \"X-SMime-Encrypt\" header) to \"fail\", \"encrypt\" or \"skip\".",
            );
            remove_header(&mut event.get_message().lock(), HEADER);
            return Ok(false);
        }
        if on_missing_certificate == OnMissingCertificate::Skip
            && !recipients.drop_missing(event)?
        {
            return Err(runtime("No S/MIME certificate found for any recipient."));
        }
        Ok(true)
    }

    /// `onMessage($event)`.
    ///
    /// # Errors
    ///
    /// The `RuntimeException` for a recipient without a certificate
    /// (`fail`), for no recipient with a certificate, or when the message
    /// would show a blind copy to the other recipients; what the
    /// repository and the encrypter throw.
    pub fn on_message(&self, event: &mut MessageEvent) -> Result<()> {
        let Some(header_value) = encryption_header(event, HEADER) else {
            return Ok(());
        };
        let on_missing_certificate = self.resolve_on_missing_certificate(&header_value);

        // the message is not locked here: a `DelayedEnvelope` reads it
        let mut recipients = Recipients::find(event, |email| {
            self.smime_repository.find_certificate_path_for(email)
        })?;
        if !recipients.missing.is_empty()
            && !self.handle_missing(event, &mut recipients, on_missing_certificate)?
        {
            return Ok(());
        }

        if recipients.paths.is_empty() {
            if on_missing_certificate == OnMissingCertificate::SendUnencrypted {
                remove_header(&mut event.get_message().lock(), HEADER);
                return Ok(());
            }
            return Err(runtime("No S/MIME certificate found for any recipient."));
        }

        let sender = event.get_envelope().lock().get_sender()?;
        let bcc_recipients: Vec<String> = event
            .get_message()
            .with_headers(|headers| disclosed_bcc_recipients(headers, &sender, &recipients.all))
            .unwrap_or_default()
            .into_iter()
            .filter(|email| recipients.paths.iter().any(|(known, _)| known == email))
            .collect();
        if !bcc_recipients.is_empty() {
            return Err(runtime(format!(
                "Unable to encrypt the message for the Bcc recipient(s) {} and for other recipients at once: an S/MIME message identifies the certificate of each of its recipients. Send the blind copies as separate messages.",
                quoted(&bcc_recipients)
            )));
        }

        if self.encrypt_for_sender {
            let sender = email_of(&sender);
            if let Some(path) = self.smime_repository.find_certificate_path_for(&sender)? {
                recipients.set_path(sender, path);
            }
        }

        let encrypted = {
            let mut message = event.get_message().lock();
            remove_header(&mut message, HEADER);
            let certificate_paths: Vec<String> =
                recipients.paths.into_iter().map(|(_, path)| path).collect();
            let encrypter = SMimeEncrypter::with_certificates(&certificate_paths, self.cipher)?;
            let Some(message) = message_ref(&message) else {
                return Ok(());
            };
            encrypter.encrypt(message)?
        };
        event.set_message(SharedMessage::from(encrypted));
        Ok(())
    }
}

fn runtime(message: impl Into<String>) -> Error {
    Error::new(Class::Runtime, message)
}

/// `strtolower($address->getAddress())`.
fn lowercase(address: &Address) -> Vec<u8> {
    address.get_address().to_ascii_lowercase()
}

/// `getDisclosedBccRecipients($headers, $envelope)`: the recipients that
/// are in neither `To` nor `Cc`, when the message has at least two
/// recipients that are not the sender.
fn disclosed_bcc_recipients(
    headers: &Headers,
    sender: &Address,
    recipients: &[Address],
) -> Vec<String> {
    let sender = lowercase(sender);
    // the last spelling of an address wins, at the place of the first
    let mut others: Vec<(Vec<u8>, &Address)> = Vec::new();
    for recipient in recipients {
        let address = lowercase(recipient);
        if address == sender {
            continue;
        }
        match others.iter_mut().find(|(known, _)| *known == address) {
            Some(entry) => entry.1 = recipient,
            None => others.push((address, recipient)),
        }
    }
    if others.len() < 2 {
        return Vec::new();
    }
    let visible: Vec<Vec<u8>> = ["To", "Cc"]
        .into_iter()
        .flat_map(|name| headers.all_named(name))
        .filter_map(|header| match header {
            Header::MailboxList(list) => Some(list.get_addresses()),
            _ => None,
        })
        .flatten()
        .map(|address| lowercase(&address))
        .collect();
    others
        .into_iter()
        .filter(|(address, _)| !visible.contains(address))
        .map(|(_, recipient)| String::from_utf8_lossy(recipient.get_address()).into_owned())
        .collect()
}

impl Callable for SmimeEncryptedMessageListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), Throwable> {
        match method {
            "onMessage" => self
                .on_message(message_event(CLASS, method, event)?)
                .map_err(throwable),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for SmimeEncryptedMessageListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(
            MessageEvent::CLASS,
            Subscription::Prioritized("onMessage", Self::PRIORITY),
        )]
    }
}
