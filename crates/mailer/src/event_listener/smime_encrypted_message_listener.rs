//! Port of Symfony\Component\Mailer\EventListener\SmimeEncryptedMessageListener.php:
//! encrypts the messages that ask for it (`X-SMime-Encrypt`) with the
//! certificates of all their recipients.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/SmimeEncryptedMessageListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;
use symfony_mime::crypto::SMimeEncrypter;

use crate::event::MessageEvent;
use crate::event_listener::signing::message_ref;
use crate::event_listener::smime_certificate_repository_interface::SmimeCertificateRepositoryInterface;
use crate::event_listener::{message_event, throwable};
use crate::exception::Result;
use crate::shared::{SharedMessage, headers_mut};

const CLASS: &str = "Symfony\\Component\\Mailer\\EventListener\\SmimeEncryptedMessageListener";

/// `final class SmimeEncryptedMessageListener implements
/// EventSubscriberInterface`.
#[derive(Clone)]
pub struct SmimeEncryptedMessageListener {
    smime_repository: Arc<dyn SmimeCertificateRepositoryInterface>,
    cipher: Option<i64>,
}

impl std::fmt::Debug for SmimeEncryptedMessageListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmimeEncryptedMessageListener")
            .field("cipher", &self.cipher)
            .finish_non_exhaustive()
    }
}

impl SmimeEncryptedMessageListener {
    /// `SmimeEncryptedMessageListener::class`.
    pub const CLASS: &'static str = CLASS;

    /// `new SmimeEncryptedMessageListener($smimeRepository, $cipher)`.
    pub fn new(
        smime_repository: Arc<dyn SmimeCertificateRepositoryInterface>,
        cipher: Option<i64>,
    ) -> Self {
        Self {
            smime_repository,
            cipher,
        }
    }

    /// `onMessage($event)`.
    ///
    /// # Errors
    ///
    /// What the encrypter throws.
    pub fn on_message(&self, event: &mut MessageEvent) -> Result<()> {
        let encrypted = {
            let mut message = event.get_message().lock();
            let Some(headers) = headers_mut(&mut message) else {
                return Ok(());
            };
            if !headers.has("X-SMime-Encrypt") {
                return Ok(());
            }
            headers.remove("X-SMime-Encrypt");

            let mut certificate_paths = Vec::new();
            let recipients = event.get_envelope().lock().get_recipients();
            for recipient in recipients {
                let email = String::from_utf8_lossy(recipient.get_address());
                let Some(path) = self.smime_repository.find_certificate_path_for(&email) else {
                    return Ok(());
                };
                certificate_paths.push(path);
            }
            if certificate_paths.is_empty() {
                return Ok(());
            }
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
            Subscription::Prioritized("onMessage", -128),
        )]
    }
}
