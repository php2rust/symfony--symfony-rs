//! Port of Symfony\Component\Mailer\Envelope.php and DelayedEnvelope.php:
//! the sender and recipients of the SMTP transaction, given or read from
//! the message's headers.
//!
//! A `DelayedEnvelope` is an [`Envelope`] made by [`Envelope::create`]:
//! until a sender or recipients are set, it reads them from the headers
//! of the message it holds (the same object as the caller's, so a header
//! added later is seen).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Envelope.php DelayedEnvelope.php

use symfony_mime::Address;
use symfony_mime::header::{Header, Headers};

use crate::exception::{Error, Result};
use crate::shared::SharedMessage;

/// `Envelope::class`.
pub const CLASS: &str = "Symfony\\Component\\Mailer\\Envelope";
/// `DelayedEnvelope::class`.
pub const DELAYED_CLASS: &str = "Symfony\\Component\\Mailer\\DelayedEnvelope";

/// What a `DelayedEnvelope` adds.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "DelayedEnvelope's two private flags"
)]
struct Delayed {
    message: SharedMessage,
    sender_set: bool,
    recipients_set: bool,
}

/// `class Envelope` (and `DelayedEnvelope`).
#[derive(Debug, Clone)]
pub struct Envelope {
    sender: Option<Address>,
    recipients: Vec<Address>,
    delayed: Option<Delayed>,
}

/// A recipient argument of `setRecipients()`: an `Address`, or a value
/// of another type (`get_debug_type()`), which is refused.
#[derive(Debug, Clone)]
pub enum Recipient {
    /// An `Address`.
    Address(Address),
    /// A value of another type, by its debug type.
    Other(String),
}

impl From<Address> for Recipient {
    fn from(address: Address) -> Self {
        Self::Address(address)
    }
}

impl Envelope {
    /// `new Envelope($sender, $recipients)`.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException`s of `setSender()` and
    /// `setRecipients()`.
    pub fn new(sender: Address, recipients: Vec<Address>) -> Result<Self> {
        Self::with_recipients(
            sender,
            recipients.into_iter().map(Recipient::Address).collect(),
        )
    }

    /// `new Envelope($sender, $recipients)` with recipients of any type.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException`s of `setSender()` and
    /// `setRecipients()`.
    pub fn with_recipients(sender: Address, recipients: Vec<Recipient>) -> Result<Self> {
        let mut envelope = Self {
            sender: None,
            recipients: Vec::new(),
            delayed: None,
        };
        envelope.set_sender(sender)?;
        envelope.set_recipients(recipients)?;
        Ok(envelope)
    }

    /// `Envelope::create($message)`: a `DelayedEnvelope` of the message.
    ///
    /// # Errors
    ///
    /// The `LogicException` for a `RawMessage`.
    pub fn create(message: &SharedMessage) -> Result<Self> {
        if message.is_raw() {
            return Err(Error::logic(
                "Cannot send a RawMessage instance without an explicit Envelope.",
            ));
        }
        Ok(Self {
            sender: None,
            recipients: Vec::new(),
            delayed: Some(Delayed {
                message: message.clone(),
                sender_set: false,
                recipients_set: false,
            }),
        })
    }

    /// `$envelope::class`.
    pub fn class(&self) -> &'static str {
        if self.delayed.is_some() {
            DELAYED_CLASS
        } else {
            CLASS
        }
    }

    /// `parent::setSender()`.
    fn check_sender(sender: &Address) -> Result<()> {
        // to ensure deliverability of bounce emails independent of UTF-8
        // capabilities of SMTP servers: /^[^@\x80-\xFF]++@/
        let address = sender.get_address();
        let local = address.iter().position(|&b| b == b'@');
        let ok = local.is_some_and(|at| at > 0 && address[..at].iter().all(|&b| b < 0x80));
        if !ok {
            return Err(Error::invalid_argument(format!(
                "Invalid sender \"{}\": non-ASCII characters not supported in local-part of email.",
                String::from_utf8_lossy(address)
            )));
        }
        Ok(())
    }

    /// `setSender()`.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` for a local part that is empty or
    /// not ASCII.
    pub fn set_sender(&mut self, sender: Address) -> Result<()> {
        Self::check_sender(&sender)?;
        self.sender = Some(sender);
        if let Some(delayed) = &mut self.delayed {
            delayed.sender_set = true;
        }
        Ok(())
    }

    /// `getSender()`.
    ///
    /// # Errors
    ///
    /// For a `DelayedEnvelope`, the `LogicException` when no header names
    /// a sender, and the `InvalidArgumentException` of `setSender()`.
    pub fn get_sender(&self) -> Result<Address> {
        if let Some(delayed) = &self.delayed
            && !delayed.sender_set
        {
            let sender = delayed
                .message
                .with_headers(sender_from_headers)
                .unwrap_or_else(|| {
                    Err(Error::logic(
                        "Unable to determine the sender of the message.",
                    ))
                })?;
            Self::check_sender(&sender)?;
            return Ok(sender);
        }
        // a sender is set by the constructor of an envelope that is not
        // delayed
        self.sender
            .clone()
            .ok_or_else(|| Error::logic("Unable to determine the sender of the message."))
    }

    /// `setRecipients()`: each recipient's address, without its name.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` for no recipient or one that is not
    /// an `Address`.
    pub fn set_recipients(&mut self, recipients: Vec<Recipient>) -> Result<()> {
        if recipients.is_empty() {
            return Err(Error::invalid_argument(
                "An envelope must have at least one recipient.",
            ));
        }
        self.recipients.clear();
        for recipient in recipients {
            match recipient {
                Recipient::Address(address) => self
                    .recipients
                    .push(Address::new(address.get_address(), "")?),
                Recipient::Other(debug_type) => {
                    return Err(Error::invalid_argument(format!(
                        "A recipient must be an instance of \"Symfony\\Component\\Mime\\Address\" (got \"{debug_type}\")."
                    )));
                }
            }
        }
        if let Some(delayed) = &mut self.delayed {
            delayed.recipients_set = !self.recipients.is_empty();
        }
        Ok(())
    }

    /// `getRecipients()`.
    pub fn get_recipients(&self) -> Vec<Address> {
        if let Some(delayed) = &self.delayed
            && !delayed.recipients_set
        {
            return delayed
                .message
                .with_headers(recipients_from_headers)
                .unwrap_or_default();
        }
        self.recipients.clone()
    }

    /// Whether `getRecipients()` gives the `Address` objects of the
    /// message's own `To`, `Cc` and `Bcc` headers, in that order (a
    /// `DelayedEnvelope` whose recipients are not set). PHP code that
    /// compares these addresses by identity (`in_array(..., true)`) can
    /// use it, as the `Address` values of this port have no identity.
    #[must_use]
    pub fn recipients_from_message(&self) -> bool {
        self.delayed
            .as_ref()
            .is_some_and(|delayed| !delayed.recipients_set)
    }

    /// `anyAddressHasUnicodeLocalpart()`.
    ///
    /// # Errors
    ///
    /// What `getSender()` throws.
    pub fn any_address_has_unicode_localpart(&self) -> Result<bool> {
        if self.get_sender()?.has_unicode_localpart() {
            return Ok(true);
        }
        Ok(self
            .get_recipients()
            .iter()
            .any(Address::has_unicode_localpart))
    }
}

/// `DelayedEnvelope::getRecipientsFromHeaders()`.
fn recipients_from_headers(headers: &Headers) -> Vec<Address> {
    let mut recipients = Vec::new();
    for name in ["to", "cc", "bcc"] {
        for header in headers.all_named(name) {
            if let Header::MailboxList(header) = header {
                recipients.extend(header.get_addresses().iter().cloned());
            }
        }
    }
    recipients
}

/// `DelayedEnvelope::getSenderFromHeaders()`.
fn sender_from_headers(headers: &Headers) -> Result<Address> {
    for name in ["Sender", "Return-Path"] {
        match headers.get(name) {
            Some(Header::Mailbox(header)) => return Ok(header.get_address().clone()),
            Some(Header::Path(header)) => return Ok(header.get_address().clone()),
            _ => {}
        }
    }
    if let Some(Header::MailboxList(from)) = headers.get("From")
        && let Some(address) = from.get_addresses().first()
    {
        return Ok(address.clone());
    }
    Err(Error::logic(
        "Unable to determine the sender of the message.",
    ))
}
