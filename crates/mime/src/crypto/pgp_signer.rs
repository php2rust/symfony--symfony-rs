//! Port of Symfony\Component\Mime\Crypto\PgpSigner (experimental
//! upstream).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Crypto/PgpSigner.php

use std::fmt;

use super::MessageRef;
use super::pgp_process::{PgpOptions, PgpProcess};
use crate::exception::{Class, Error, Result};
use crate::message::Message;
use crate::part::{MultipartPart, Part, PgpPart};

/// `PgpSigner`: signs the body of a message (PGP/MIME, RFC 3156).
#[derive(Clone)]
pub struct PgpSigner {
    pgp_process: PgpProcess,
    digest_algorithm: String,
    signing_key: String,
    public_key: Option<String>,
    secret_key_passphrase: Option<String>,
}

impl fmt::Debug for PgpSigner {
    /// Without the passphrase (`#[\SensitiveParameter]`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PgpSigner")
            .field("pgp_process", &self.pgp_process)
            .field("digest_algorithm", &self.digest_algorithm)
            .field("signing_key", &self.signing_key)
            .field("public_key", &self.public_key)
            .finish_non_exhaustive()
    }
}

impl PgpSigner {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Crypto\\PgpSigner";

    /// `new PgpSigner($signingKey, $publicKey, $secretKeyPassphrase,
    /// $options)`: the paths of the secret key and of the public key to
    /// attach.
    pub fn new(
        signing_key: &str,
        public_key: Option<&str>,
        secret_key_passphrase: Option<&str>,
        options: PgpOptions,
    ) -> Self {
        Self {
            digest_algorithm: options.digest_algorithm.clone(),
            pgp_process: PgpProcess::from_options(options),
            signing_key: signing_key.to_owned(),
            public_key: public_key.map(str::to_owned),
            secret_key_passphrase: secret_key_passphrase.map(str::to_owned),
        }
    }

    /// `sign($message)`.
    pub fn sign<'a>(&self, message: impl Into<MessageRef<'a>>) -> Result<Message> {
        let message = message.into();
        let body = self.attach_public_key(message.body()?)?;
        let output = self.pgp_process.sign(
            &body.to_string()?,
            &self.signing_key,
            self.secret_key_passphrase.as_deref(),
        )?;
        let part = MultipartPart::pgp_signed(
            &self.digest_algorithm,
            [body, Part::Pgp(PgpPart::signature(output)?)],
        )?;
        Ok(Message::new(
            Some(message.get_headers().clone()),
            Some(Part::Multipart(part)),
        ))
    }

    fn attach_public_key(&self, part: Part) -> Result<Part> {
        let Some(public_key) = &self.public_key else {
            return Ok(part);
        };
        let content = std::fs::read(public_key).map_err(|_| {
            Error::new(
                Class::Runtime,
                format!("Unable to read public key file \"{public_key}\"."),
            )
        })?;
        Ok(Part::Multipart(MultipartPart::mixed([
            part,
            Part::Pgp(PgpPart::key(content, None)?),
        ])))
    }
}
