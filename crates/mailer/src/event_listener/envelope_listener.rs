//! Port of Symfony\Component\Mailer\EventListener\EnvelopeListener.php:
//! sets the sender and the recipients of the envelope (manipulates the
//! envelope, not the message headers).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/EnvelopeListener.php

use php2rs_compatibility_tools::regex::Pcre;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;
use symfony_mime::Address;
use symfony_mime::address::AddressArg;

use crate::envelope::Recipient;
use crate::event::MessageEvent;
use crate::event_listener::{message_event, throwable};
use crate::exception::Result;

const CLASS: &str = "Symfony\\Component\\Mailer\\EventListener\\EnvelopeListener";

/// `class EnvelopeListener implements EventSubscriberInterface`.
#[derive(Debug, Clone)]
pub struct EnvelopeListener {
    sender: Option<Address>,
    recipients: Option<Vec<Address>>,
    /// Regular expressions (without delimiters) of the recipients kept
    /// besides the forced ones.
    allowed_recipients: Vec<String>,
}

impl EnvelopeListener {
    /// `EnvelopeListener::class`.
    pub const CLASS: &'static str = CLASS;

    /// `new EnvelopeListener($sender, $recipients, $allowedRecipients)`.
    ///
    /// # Errors
    ///
    /// What `Address::create()` and `Address::createArray()` throw.
    pub fn new<T: Into<AddressArg>>(
        sender: Option<AddressArg>,
        recipients: Option<Vec<T>>,
        allowed_recipients: Vec<String>,
    ) -> Result<Self> {
        Ok(Self {
            sender: sender.map(Address::create).transpose()?,
            recipients: recipients.map(Address::create_array).transpose()?,
            allowed_recipients,
        })
    }

    /// `onMessage($event)`.
    ///
    /// # Errors
    ///
    /// What `setSender()`, `setRecipients()` and the regular expressions
    /// throw.
    pub fn on_message(&self, event: &mut MessageEvent) -> Result<()> {
        if let Some(sender) = &self.sender {
            event.get_envelope().lock().set_sender(sender.clone())?;
            let added = event.get_message().with_headers_mut(|headers| {
                if !headers.has("Sender") && !headers.has("From") {
                    headers
                        .add_mailbox_header("Sender", sender.clone())
                        .map(|_| ())
                } else {
                    Ok(())
                }
            });
            added.transpose()?;
        }

        let Some(forced) = self.recipients.as_ref().filter(|r| !r.is_empty()) else {
            return Ok(());
        };
        let mut recipients = forced.clone();
        if !self.allowed_recipients.is_empty() {
            let current = event.get_envelope().lock().get_recipients();
            for recipient in current {
                for allowed in &self.allowed_recipients {
                    let mut pattern = b"{\\A".to_vec();
                    pattern.extend_from_slice(allowed.as_bytes());
                    pattern.extend_from_slice(b"\\z}");
                    let matched = Pcre::new(&pattern)
                        .ok()
                        .and_then(|re| re.is_match(recipient.get_address()).ok())
                        .unwrap_or(false);
                    if !matched {
                        continue;
                    }
                    // dedup
                    let known = recipients.iter().any(|r| {
                        r.get_name() == recipient.get_name()
                            && r.get_address() == recipient.get_address()
                    });
                    if !known {
                        recipients.push(recipient);
                    }
                    break;
                }
            }
        }
        event
            .get_envelope()
            .lock()
            .set_recipients(recipients.into_iter().map(Recipient::Address).collect())
    }
}

impl Callable for EnvelopeListener {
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

impl EventSubscriber for EnvelopeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        // the last one, to allow header changes by other listeners first
        vec![(
            MessageEvent::CLASS,
            Subscription::Prioritized("onMessage", -255),
        )]
    }
}
