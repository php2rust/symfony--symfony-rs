//! The Crypto namespace: DKIM signatures and S/MIME signing and
//! encryption. What PHP's ext-openssl does with OpenSSL is done in Rust
//! ([`pkcs7`], [`der`]), on the `RustCrypto` crates `rsa`, `sha2` and block cipher
//! crates.
//!
//! The signers take a [`MessageRef`]: a `Message` or an `Email` (PHP's
//! `Message $message` parameter).
//!
//! Upstream: none

pub mod der;
pub mod dkim_options;
pub mod dkim_signer;
pub mod pkcs7;
pub mod smime;
pub mod smime_encrypter;
pub mod smime_signer;

pub use dkim_options::DkimOptions;
pub use dkim_signer::DkimSigner;
pub use smime_encrypter::SMimeEncrypter;
pub use smime_signer::SMimeSigner;

use crate::email::Email;
use crate::exception::Result;
use crate::header::Headers;
use crate::message::Message;
use crate::part::Part;

/// A `Message` argument: a `Message` or an `Email`, whose methods the
/// signers call.
#[derive(Debug, Clone, Copy)]
pub enum MessageRef<'a> {
    Message(&'a Message),
    Email(&'a Email),
}

impl<'a> From<&'a Message> for MessageRef<'a> {
    fn from(message: &'a Message) -> Self {
        Self::Message(message)
    }
}

impl<'a> From<&'a Email> for MessageRef<'a> {
    fn from(email: &'a Email) -> Self {
        Self::Email(email)
    }
}

impl<'a> MessageRef<'a> {
    /// `getHeaders()`.
    pub fn get_headers(self) -> &'a Headers {
        match self {
            Self::Message(m) => m.get_headers(),
            Self::Email(e) => e.get_headers(),
        }
    }

    /// `getPreparedHeaders()`.
    pub fn get_prepared_headers(self) -> Result<Headers> {
        match self {
            Self::Message(m) => m.get_prepared_headers(),
            Self::Email(e) => e.get_prepared_headers(),
        }
    }

    /// `getBody()`: an `Email` without a body generates one.
    pub fn get_body(self) -> Result<Option<Part>> {
        match self {
            Self::Message(m) => Ok(m.get_body().cloned()),
            Self::Email(e) => e.get_body().map(Some),
        }
    }

    /// `toIterable()`.
    pub fn to_iterable(self) -> Result<Vec<Vec<u8>>> {
        match self {
            Self::Message(m) => m.to_iterable(),
            Self::Email(e) => e.to_iterable(),
        }
    }
}
