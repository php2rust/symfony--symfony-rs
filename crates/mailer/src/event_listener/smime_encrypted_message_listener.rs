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
use symfony_mime::Address;
use symfony_mime::crypto::SMimeEncrypter;
use symfony_mime::header::{Header, Headers};

use crate::event::MessageEvent;
use crate::event_listener::signing::message_ref;
use crate::event_listener::smime_certificate_repository_interface::SmimeCertificateRepositoryInterface;
use crate::event_listener::{message_event, throwable};
use crate::exception::{Class, Error, Result};
use crate::shared::{SharedMessage, headers, headers_mut};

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
    /// The `RuntimeException` when the message would show a blind copy to
    /// the other recipients; what the encrypter throws.
    pub fn on_message(&self, event: &mut MessageEvent) -> Result<()> {
        {
            let mut message = event.get_message().lock();
            let Some(headers) = headers_mut(&mut message) else {
                return Ok(());
            };
            if !headers.has("X-SMime-Encrypt") {
                return Ok(());
            }
            headers.remove("X-SMime-Encrypt");
        }

        // the message is not locked here: a `DelayedEnvelope` reads it
        let recipients = event.get_envelope().lock().get_recipients();
        let mut certificate_paths = Vec::new();
        for recipient in &recipients {
            let email = String::from_utf8_lossy(recipient.get_address());
            let Some(path) = self.smime_repository.find_certificate_path_for(&email)? else {
                return Ok(());
            };
            certificate_paths.push(path);
        }
        if certificate_paths.is_empty() {
            return Ok(());
        }

        let sender = event.get_envelope().lock().get_sender()?;
        let encrypted = {
            let message = event.get_message().lock();
            let bcc_recipients = headers(&message)
                .map_or_default(|headers| disclosed_bcc_recipients(headers, &sender, &recipients));
            if !bcc_recipients.is_empty() {
                return Err(Error::new(
                    Class::Runtime,
                    format!(
                        "Unable to encrypt the message for the Bcc recipient(s) \"{}\" and for other recipients at once: an S/MIME message identifies the certificate of each of its recipients. Send the blind copies as separate messages.",
                        bcc_recipients.join("\", \"")
                    ),
                ));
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
            Subscription::Prioritized("onMessage", -128),
        )]
    }
}
