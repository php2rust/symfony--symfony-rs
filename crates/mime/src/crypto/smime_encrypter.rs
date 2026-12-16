//! Port of Symfony\Component\Mime\Crypto\SMimeEncrypter.
//!
//! `openssl_pkcs7_encrypt()` is OpenSSL's `PKCS7_encrypt()` and
//! `SMIME_write_PKCS7()`, called here through the `openssl` crate.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Crypto/SMimeEncrypter.php

use super::MessageRef;
use super::der::Certificate;
use super::pkcs7::{self, Cipher, NO_START_LINE};
use super::smime::{convert_message_to_smime_part, file_path, normalize_file_path};
use crate::exception::{Class, Error, Result};
use crate::message::Message;
use crate::part::Part;

/// PHP's `OPENSSL_CIPHER_*` constants.
pub const OPENSSL_CIPHER_RC2_40: i64 = 0;
pub const OPENSSL_CIPHER_RC2_128: i64 = 1;
pub const OPENSSL_CIPHER_RC2_64: i64 = 2;
pub const OPENSSL_CIPHER_DES: i64 = 3;
pub const OPENSSL_CIPHER_3DES: i64 = 4;
pub const OPENSSL_CIPHER_AES_128_CBC: i64 = 5;
pub const OPENSSL_CIPHER_AES_192_CBC: i64 = 6;
pub const OPENSSL_CIPHER_AES_256_CBC: i64 = 7;

/// The cipher of an `OPENSSL_CIPHER_*` constant.
fn cipher(id: i64) -> Option<Cipher> {
    Some(match id {
        OPENSSL_CIPHER_RC2_40 => Cipher::Rc2_40,
        OPENSSL_CIPHER_RC2_128 => Cipher::Rc2_128,
        OPENSSL_CIPHER_RC2_64 => Cipher::Rc2_64,
        OPENSSL_CIPHER_DES => Cipher::Des,
        OPENSSL_CIPHER_3DES => Cipher::Des3,
        OPENSSL_CIPHER_AES_128_CBC => Cipher::Aes128,
        OPENSSL_CIPHER_AES_192_CBC => Cipher::Aes192,
        OPENSSL_CIPHER_AES_256_CBC => Cipher::Aes256,
        _ => return None,
    })
}

/// Why encryption failed: an OpenSSL error, or a step before OpenSSL
/// (which leaves `openssl_error_string()` empty).
fn failed(error: Option<&str>) -> Error {
    Error::new(
        Class::Runtime,
        format!(
            "Failed to encrypt S/Mime message. Error: \"{}\".",
            error.unwrap_or_default()
        ),
    )
}

/// `SMimeEncrypter`: encrypts a whole message for its recipients'
/// certificates (S/MIME, PKCS #7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SMimeEncrypter {
    certs: Vec<String>,
    cipher: i64,
}

impl SMimeEncrypter {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Crypto\\SMimeEncrypter";

    /// `new SMimeEncrypter($certificate, $cipher)`: the path of a PEM
    /// certificate; the cipher is an `OPENSSL_CIPHER_*` constant
    /// (`OPENSSL_CIPHER_AES_256_CBC` by default).
    pub fn new(certificate: &str, cipher: Option<i64>) -> Result<Self> {
        Self::with_certificates(&[certificate], cipher)
    }

    /// `new SMimeEncrypter([$certificate, ...], $cipher)`: one recipient
    /// per certificate (the array's keys are not used).
    pub fn with_certificates<S: AsRef<str>>(
        certificates: &[S],
        cipher: Option<i64>,
    ) -> Result<Self> {
        let certs = certificates
            .iter()
            .map(|c| normalize_file_path(c.as_ref()))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            certs,
            cipher: cipher.unwrap_or(OPENSSL_CIPHER_AES_256_CBC),
        })
    }

    /// `encrypt($message)`: a new `Message` with the message's headers
    /// and an `application/pkcs7-mime` body.
    pub fn encrypt<'a>(&self, message: impl Into<MessageRef<'a>>) -> Result<Message> {
        let message = message.into();
        let input = message.to_iterable()?.concat();

        let mut certs = Vec::with_capacity(self.certs.len());
        for path in &self.certs {
            let pem = std::fs::read(file_path(path)).map_err(|_| failed(None))?;
            let cert = Certificate::from_pem(&pem)
                .into_iter()
                .next()
                .ok_or_else(|| failed(Some(NO_START_LINE)))?;
            certs.push(cert);
        }
        let cipher = cipher(self.cipher).ok_or_else(|| failed(None))?;
        let output = pkcs7::encrypt(&certs, &input, cipher, 0)
            .and_then(|der| pkcs7::smime_write(&der, Some(&input), "enveloped-data", 0))
            .map_err(|e| failed(Some(&e)))?;

        let mut part = convert_message_to_smime_part(&output, "application", "pkcs7-mime")?;
        part.get_headers_mut()
            .add_text_header("Content-Transfer-Encoding", "base64")?
            .add_parameterized_header(
                "Content-Disposition",
                "attachment",
                [("name", Some("smime.p7m"))],
            )?;
        Ok(Message::new(
            Some(message.get_headers().clone()),
            Some(Part::SMime(part)),
        ))
    }
}
