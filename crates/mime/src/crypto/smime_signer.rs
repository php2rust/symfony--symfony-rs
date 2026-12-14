//! Port of Symfony\Component\Mime\Crypto\SMimeSigner.
//!
//! `openssl_pkcs7_sign()` is OpenSSL's `PKCS7_sign()` and
//! `SMIME_write_PKCS7()`, called here through the `openssl` crate.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Crypto/SMimeSigner.php

use openssl::pkcs7::{Pkcs7, Pkcs7Flags};
use openssl::pkey::PKey;
use openssl::stack::Stack;
use openssl::x509::X509;
use symfony_finder::fs;

use super::smime::{convert_message_to_smime_part, file_path, normalize_file_path};
use super::{MessageRef, openssl_error_string};
use crate::exception::{Class, Error, Result};
use crate::message::Message;
use crate::part::Part;

/// `PKCS7_DETACHED`.
pub const PKCS7_DETACHED: i64 = 64;

/// `SMimeSigner`: signs the body of a message (S/MIME, PKCS #7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SMimeSigner {
    sign_certificate: String,
    sign_private_key: String,
    passphrase: Option<String>,
    sign_options: i64,
    extra_certs: Option<String>,
}

/// Why signing failed: an OpenSSL error, or a step before OpenSSL (which
/// leaves `openssl_error_string()` empty).
fn failed(error: Option<&openssl::error::ErrorStack>) -> Error {
    Error::new(
        Class::Runtime,
        format!(
            "Failed to sign S/Mime message. Error: \"{}\".",
            error.map_or_else(String::new, openssl_error_string)
        ),
    )
}

impl SMimeSigner {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Crypto\\SMimeSigner";

    /// `new SMimeSigner($certificate, $privateKey, $privateKeyPassphrase,
    /// $extraCerts, $signOptions)`: the paths of PEM files; the options
    /// are `openssl_pkcs7_sign()`'s `PKCS7_*` flags (`PKCS7_DETACHED` by
    /// default).
    pub fn new(
        certificate: &str,
        private_key: &str,
        private_key_passphrase: Option<&str>,
        extra_certs: Option<&str>,
        sign_options: Option<i64>,
    ) -> Result<Self> {
        let sign_certificate = normalize_file_path(certificate)?;
        let sign_private_key = normalize_file_path(private_key)?;
        // $extraCerts ? realpath($extraCerts) : null; a false realpath()
        // is stored as ''.
        let extra_certs = extra_certs
            .filter(|path| !path.is_empty() && *path != "0")
            .map(|path| {
                fs::realpath(path.as_bytes()).map_or_else(String::new, |real| {
                    String::from_utf8_lossy(&real).into_owned()
                })
            });
        Ok(Self {
            sign_certificate,
            sign_private_key,
            passphrase: private_key_passphrase.map(str::to_owned),
            sign_options: sign_options.unwrap_or(PKCS7_DETACHED),
            extra_certs,
        })
    }

    /// `sign($message)`: a new `Message` with the message's headers and
    /// a `multipart/signed` body.
    pub fn sign<'a>(&self, message: impl Into<MessageRef<'a>>) -> Result<Message> {
        let message = message.into();
        let Some(body) = message.get_body()? else {
            return Err(Error::new(
                Class::PhpError,
                "Call to a member function toIterable() on null",
            ));
        };
        let input = body.to_iterable()?.concat();

        let read = |path: &str| std::fs::read(file_path(path)).map_err(|_| failed(None));
        let certificate =
            X509::from_pem(&read(&self.sign_certificate)?).map_err(|e| failed(Some(&e)))?;
        let key = PKey::private_key_from_pem_passphrase(
            &read(&self.sign_private_key)?,
            self.passphrase.as_deref().unwrap_or_default().as_bytes(),
        )
        .map_err(|e| failed(Some(&e)))?;
        let mut others = Stack::new().map_err(|e| failed(Some(&e)))?;
        if let Some(path) = &self.extra_certs {
            let pem = std::fs::read(path).map_err(|_| failed(None))?;
            for cert in X509::stack_from_pem(&pem).map_err(|e| failed(Some(&e)))? {
                others.push(cert).map_err(|e| failed(Some(&e)))?;
            }
        }
        let flags = Pkcs7Flags::from_bits_retain(
            i32::try_from(self.sign_options).map_err(|_| failed(None))?,
        );
        let output = Pkcs7::sign(&certificate, &key, &others, &input, flags)
            .and_then(|p7| p7.to_smime(&input, flags))
            .map_err(|e| failed(Some(&e)))?;

        let part = convert_message_to_smime_part(&output, "multipart", "signed")?;
        Ok(Message::new(
            Some(message.get_headers().clone()),
            Some(Part::SMime(part)),
        ))
    }
}
