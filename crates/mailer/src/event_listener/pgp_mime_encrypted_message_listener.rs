//! Port of
//! Symfony\Component\Mailer\EventListener\PgpMimeEncryptedMessageListener.php:
//! encrypts the messages that ask for it (`X-Pgp-Encrypt`) with the PGP
//! public keys of their recipients.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/PgpMimeEncryptedMessageListener.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;
use symfony_mime::Message;
use symfony_mime::crypto::{MessageRef, PgpEncrypter};

use crate::event::MessageEvent;
use crate::event_listener::pgp_public_key_repository_interface::PgpPublicKeyRepositoryInterface;
use crate::event_listener::signing::{
    Recipients, email_of, encryption_header, message_ref, missing_context, quoted, remove_header,
};
use crate::event_listener::{message_event, throwable};
use crate::exception::{Error, Result};
use crate::shared::SharedMessage;

const CLASS: &str = "Symfony\\Component\\Mailer\\EventListener\\PgpMimeEncryptedMessageListener";

/// `\Closure(Message, array<string, string>): Message $encrypter`: the
/// message, and the path of the public key by address.
pub type PgpEncrypterClosure =
    Arc<dyn Fn(MessageRef<'_>, &[(&str, &str)]) -> symfony_mime::Result<Message> + Send + Sync>;

/// What the listener does when a recipient has no
/// PGP public key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnMissingKey {
    /// `ON_MISSING_KEY_FAIL`: a `KeyNotFoundException`.
    #[default]
    Fail,
    /// `ON_MISSING_KEY_ENCRYPT`: encrypt for the recipients that have a
    /// key; the others get a message that they cannot read.
    Encrypt,
    /// `ON_MISSING_KEY_SKIP`: encrypt for the recipients that have a key,
    /// and take the others out of the envelope.
    Skip,
}

impl OnMissingKey {
    /// The value of the PHP constant.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fail => "fail",
            Self::Encrypt => "encrypt",
            Self::Skip => "skip",
        }
    }
}

/// `final class PgpMimeEncryptedMessageListener implements
/// EventSubscriberInterface`.
#[derive(Clone)]
pub struct PgpMimeEncryptedMessageListener {
    pgp_repository: Arc<dyn PgpPublicKeyRepositoryInterface>,
    encrypter: PgpEncrypterClosure,
    on_missing_key: OnMissingKey,
    encrypt_for_sender: bool,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl std::fmt::Debug for PgpMimeEncryptedMessageListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PgpMimeEncryptedMessageListener")
            .field("on_missing_key", &self.on_missing_key)
            .field("encrypt_for_sender", &self.encrypt_for_sender)
            .finish_non_exhaustive()
    }
}

fn key_not_found(message: impl Into<String>) -> Error {
    symfony_mime::Error::new(symfony_mime::Class::KeyNotFound, message).into()
}

impl PgpMimeEncryptedMessageListener {
    /// `PgpMimeEncryptedMessageListener::class`.
    pub const CLASS: &'static str = CLASS;
    /// `PgpMimeEncryptedMessageListener::PRIORITY`.
    pub const PRIORITY: i64 = -200;

    /// `new PgpMimeEncryptedMessageListener($pgpRepository, $encrypter,
    /// $onMissingKey, $encryptForSender, $logger)`.
    pub fn new(
        pgp_repository: Arc<dyn PgpPublicKeyRepositoryInterface>,
        encrypter: PgpEncrypterClosure,
        on_missing_key: OnMissingKey,
        encrypt_for_sender: bool,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            pgp_repository,
            encrypter,
            on_missing_key,
            encrypt_for_sender,
            logger,
        }
    }

    /// `$encrypter->encrypt(...)`, as the `$encrypter` argument.
    pub fn encrypter(encrypter: Arc<PgpEncrypter>) -> PgpEncrypterClosure {
        Arc::new(move |message, public_keys| encrypter.encrypt(message, public_keys))
    }

    /// `resolveOnMissingKey($headerValue)`.
    fn resolve_on_missing_key(&self, header_value: &str) -> OnMissingKey {
        [
            OnMissingKey::Fail,
            OnMissingKey::Encrypt,
            OnMissingKey::Skip,
        ]
        .into_iter()
        .find(|value| value.as_str() == header_value)
        .unwrap_or(self.on_missing_key)
    }

    /// `onMessage($event)`.
    ///
    /// # Errors
    ///
    /// The `KeyNotFoundException` for a recipient without a key (`fail`),
    /// or for no recipient with a key; what the repository and the
    /// encrypter throw.
    pub fn on_message(&self, event: &mut MessageEvent) -> Result<()> {
        let Some(header_value) = encryption_header(event, "X-Pgp-Encrypt") else {
            return Ok(());
        };
        let on_missing_key = self.resolve_on_missing_key(&header_value);

        // the message is not locked here: a `DelayedEnvelope` reads it
        let mut recipients = Recipients::find(event, |email| {
            self.pgp_repository.find_public_key_path_for(email)
        })?;

        if !recipients.missing.is_empty() {
            if on_missing_key == OnMissingKey::Fail {
                return Err(key_not_found(format!(
                    "No PGP public key found for recipient(s) {}.",
                    quoted(&recipients.missing)
                )));
            }
            if let Some(logger) = &self.logger {
                logger.warning(
                    "Some recipients have no PGP public key.",
                    missing_context(
                        &recipients.missing,
                        "on_missing_key",
                        on_missing_key.as_str(),
                    ),
                );
            }
            if on_missing_key == OnMissingKey::Skip && !recipients.drop_missing(event)? {
                return Err(key_not_found("No PGP public key found for any recipient."));
            }
        }

        if recipients.paths.is_empty() {
            return Err(key_not_found("No PGP public key found for any recipient."));
        }

        if self.encrypt_for_sender {
            let sender = email_of(&event.get_envelope().lock().get_sender()?);
            if let Some(path) = self.pgp_repository.find_public_key_path_for(&sender)? {
                recipients.set_path(sender, path);
            }
        }

        let encrypted = {
            let mut message = event.get_message().lock();
            remove_header(&mut message, "X-Pgp-Encrypt");
            let Some(message) = message_ref(&message) else {
                return Ok(());
            };
            let public_keys: Vec<(&str, &str)> = recipients
                .paths
                .iter()
                .map(|(email, path)| (email.as_str(), path.as_str()))
                .collect();
            (self.encrypter)(message, &public_keys)?
        };
        event.set_message(SharedMessage::from(encrypted));
        Ok(())
    }
}

impl Callable for PgpMimeEncryptedMessageListener {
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

impl EventSubscriber for PgpMimeEncryptedMessageListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(
            MessageEvent::CLASS,
            Subscription::Prioritized("onMessage", Self::PRIORITY),
        )]
    }
}
