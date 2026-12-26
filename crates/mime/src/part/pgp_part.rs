//! Port of Symfony\Component\Mime\Part\AbstractPgpPart and its
//! subclasses: one [`PgpPart`] with a [`Pgp`] kind (RFC 3156).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Part/AbstractPgpPart.php Part/PgpEncryptedInitializationPart.php Part/PgpEncryptedMessagePart.php Part/PgpKeyPart.php Part/PgpSignaturePart.php

use crate::exception::Result;
use crate::header::{HeaderBody, HeaderType, Headers};

/// The subclass of a [`PgpPart`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pgp {
    /// `PgpEncryptedInitializationPart`.
    EncryptedInitialization,
    /// `PgpEncryptedMessagePart`.
    EncryptedMessage,
    /// `PgpKeyPart`.
    Key,
    /// `PgpSignaturePart`.
    Signature,
}

impl Pgp {
    /// Every subclass.
    pub(crate) const ALL: [Self; 4] = [
        Self::EncryptedInitialization,
        Self::EncryptedMessage,
        Self::Key,
        Self::Signature,
    ];

    /// The PHP class.
    pub const fn class(self) -> &'static str {
        match self {
            Self::EncryptedInitialization => {
                "Symfony\\Component\\Mime\\Part\\PgpEncryptedInitializationPart"
            }
            Self::EncryptedMessage => "Symfony\\Component\\Mime\\Part\\PgpEncryptedMessagePart",
            Self::Key => "Symfony\\Component\\Mime\\Part\\PgpKeyPart",
            Self::Signature => "Symfony\\Component\\Mime\\Part\\PgpSignaturePart",
        }
    }
}

/// `AbstractPgpPart`: a body that is not encoded, and its headers.
#[derive(Debug, Clone, PartialEq)]
pub struct PgpPart {
    kind: Pgp,
    headers: Headers,
    body: Vec<u8>,
}

impl PgpPart {
    fn with(kind: Pgp, body: impl AsRef<[u8]>) -> Self {
        Self::from_raw(kind, Headers::default(), body.as_ref().to_vec())
    }

    /// A part made from stored properties, as `unserialize()` restores it.
    pub(crate) fn from_raw(kind: Pgp, headers: Headers, body: Vec<u8>) -> Self {
        Self {
            kind,
            headers,
            body,
        }
    }

    /// `new PgpEncryptedInitializationPart()`.
    pub fn encrypted_initialization() -> Result<Self> {
        let mut part = Self::with(Pgp::EncryptedInitialization, "Version: 1\r\n");
        part.headers
            .add_text_header("Content-Disposition", "attachment")?;
        Ok(part)
    }

    /// `new PgpEncryptedMessagePart($body)`.
    pub fn encrypted_message(body: impl AsRef<[u8]>) -> Result<Self> {
        let mut part = Self::with(Pgp::EncryptedMessage, body);
        part.headers.add_parameterized_header(
            "Content-Disposition",
            "inline",
            [("filename", Some("msg.asc"))],
        )?;
        Ok(part)
    }

    /// `new PgpKeyPart($key, $keyName)`: `public-key.asc` is the default
    /// name.
    pub fn key(key: impl AsRef<[u8]>, key_name: Option<&str>) -> Result<Self> {
        let mut part = Self::with(Pgp::Key, key);
        part.headers.add_parameterized_header(
            "Content-Disposition",
            "attachment",
            [("filename", Some(key_name.unwrap_or("public-key.asc")))],
        )?;
        Ok(part)
    }

    /// `new PgpSignaturePart($signature)`.
    pub fn signature(signature: impl AsRef<[u8]>) -> Result<Self> {
        let mut part = Self::with(Pgp::Signature, signature);
        part.headers
            .add_parameterized_header(
                "Content-Type",
                "application/pgp-signature",
                [("name", Some("OpenPGP_signature.asc"))],
            )?
            .add_parameterized_header(
                "Content-Disposition",
                "attachment",
                [("filename", Some("OpenPGP_signature"))],
            )?
            .add_text_header("Content-Description", "OpenPGP digital signature")?;
        Ok(part)
    }

    /// The subclass.
    pub fn kind(&self) -> Pgp {
        self.kind
    }

    /// The PHP class.
    pub fn class(&self) -> &'static str {
        self.kind.class()
    }

    /// `getHeaders()`.
    pub fn get_headers(&self) -> &Headers {
        &self.headers
    }

    /// `getHeaders()`, to change them.
    pub fn get_headers_mut(&mut self) -> &mut Headers {
        &mut self.headers
    }

    /// `getMediaType()`.
    #[expect(clippy::unused_self, reason = "a method of every part class")]
    pub fn get_media_type(&self) -> &'static str {
        "application"
    }

    /// `getMediaSubtype()`.
    pub fn get_media_subtype(&self) -> &'static str {
        match self.kind {
            Pgp::EncryptedInitialization => "pgp-encrypted",
            Pgp::EncryptedMessage => "octet-stream",
            Pgp::Key => "pgp-keys",
            Pgp::Signature => "pgp-signature",
        }
    }

    /// `$body`.
    pub(crate) fn body(&self) -> &[u8] {
        &self.body
    }

    /// `bodyToString()`.
    pub fn body_to_string(&self) -> Vec<u8> {
        self.body.clone()
    }

    /// `bodyToIterable()`.
    pub fn body_to_iterable(&self) -> Vec<Vec<u8>> {
        vec![self.body.clone()]
    }

    /// `getPreparedHeaders()`.
    pub fn get_prepared_headers(&self) -> Result<Headers> {
        let mut headers = self.headers.clone();
        headers.set_header_body(
            HeaderType::Parameterized,
            "Content-Type",
            HeaderBody::Text(self.as_debug_string().into_bytes()),
        )?;
        Ok(headers)
    }

    /// `asDebugString()`: the media type.
    pub fn as_debug_string(&self) -> String {
        format!("{}/{}", self.get_media_type(), self.get_media_subtype())
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        Ok(self.to_iterable()?.concat())
    }

    /// `toIterable()`.
    pub fn to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        Ok(vec![
            self.get_prepared_headers()?.to_string()?,
            b"\r\n".to_vec(),
            self.body.clone(),
        ])
    }
}
