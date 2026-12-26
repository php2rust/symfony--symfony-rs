//! Port of Symfony\Component\Mime\Crypto\PgpEncrypter (experimental
//! upstream).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Crypto/PgpEncrypter.php

use super::MessageRef;
use super::pgp_process::{PgpOptions, PgpProcess};
use crate::exception::{Class, Error, Result};
use crate::header::Header;
use crate::message::Message;
use crate::part::{MultipartPart, Part, PgpPart};

/// `PgpEncrypter`: encrypts the body of a message for its recipients'
/// public keys (PGP/MIME, RFC 3156).
#[derive(Debug, Clone)]
pub struct PgpEncrypter {
    pgp_process: PgpProcess,
    hide_recipients: bool,
}

impl PgpEncrypter {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Crypto\\PgpEncrypter";

    /// `new PgpEncrypter($options)`: by default only the key ids of the
    /// `Bcc` recipients are hidden; `hide_recipients` hides every one.
    pub fn new(options: PgpOptions) -> Self {
        Self {
            hide_recipients: options.hide_recipients,
            pgp_process: PgpProcess::from_options(options),
        }
    }

    /// `encrypt($message, $recipientKeys)`: the paths of the recipients'
    /// public keys, by email address.
    pub fn encrypt<'a>(
        &self,
        message: impl Into<MessageRef<'a>>,
        recipient_keys: &[(&str, &str)],
    ) -> Result<Message> {
        let message = message.into();
        if recipient_keys.is_empty() {
            return Err(Error::new(Class::KeyNotFound, "No recipient keys found."));
        }
        let data = message.body()?.to_string()?;
        let output = self.pgp_process.encrypt(
            &data,
            recipient_keys,
            &self.resolve_hidden_recipients(message, recipient_keys),
        )?;
        let part = MultipartPart::pgp_encrypted([
            Part::Pgp(PgpPart::encrypted_initialization()?),
            Part::Pgp(PgpPart::encrypted_message(output)?),
        ])?;
        Ok(Message::new(
            Some(message.get_headers().clone()),
            Some(Part::Multipart(part)),
        ))
    }

    fn resolve_hidden_recipients<'k>(
        &self,
        message: MessageRef<'_>,
        recipient_keys: &[(&'k str, &str)],
    ) -> Vec<&'k str> {
        let recipients = recipient_keys.iter().map(|(recipient, _)| *recipient);
        if self.hide_recipients {
            return recipients.collect();
        }
        let Some(Header::MailboxList(bcc)) = message.get_headers().get("Bcc") else {
            return Vec::new();
        };
        let bcc = bcc.get_addresses();
        recipients
            .filter(|recipient| bcc.iter().any(|a| a.get_address() == recipient.as_bytes()))
            .collect()
    }
}

impl Default for PgpEncrypter {
    fn default() -> Self {
        Self::new(PgpOptions::default())
    }
}
