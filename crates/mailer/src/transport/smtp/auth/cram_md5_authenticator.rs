//! Port of Symfony\Component\Mailer\Transport\Smtp\Auth\CramMd5Authenticator.php:
//! `AUTH CRAM-MD5` (RFC 2195), with upstream's HMAC-MD5.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/Auth/CramMd5Authenticator.php

use std::fmt::Write as _;

use openssl::hash::{MessageDigest, hash};

use super::authenticator_interface::AuthenticatorInterface;
use crate::exception::{Error, Result};
use crate::transport::smtp::esmtp_transport::EsmtpClient;

/// `class CramMd5Authenticator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CramMd5Authenticator;

/// `md5($data, true)`.
fn md5(data: &[u8]) -> Result<Vec<u8>> {
    hash(MessageDigest::md5(), data)
        .map(|digest| digest.to_vec())
        .map_err(|error| Error::transport(error.to_string()))
}

/// `getResponse($secret, $challenge)`: `md5()` of the HMAC, in hex.
fn get_response(secret: &[u8], challenge: &[u8]) -> Result<String> {
    if secret.is_empty() || secret == b"0" {
        return Err(Error::invalid_argument("A non-empty secret is required."));
    }
    let mut secret = if secret.len() > 64 {
        md5(secret)?
    } else {
        secret.to_vec()
    };
    secret.resize(64, 0);
    let pad = |byte: u8| secret.iter().map(|b| b ^ byte).collect::<Vec<u8>>();
    let mut inner = pad(0x36);
    inner.extend_from_slice(challenge);
    let mut outer = pad(0x5c);
    outer.extend_from_slice(&md5(&inner)?);
    Ok(md5(&outer)?.iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    }))
}

impl AuthenticatorInterface for CramMd5Authenticator {
    fn get_auth_keyword(&self) -> &'static str {
        "CRAM-MD5"
    }

    fn authenticate(&self, client: &mut EsmtpClient<'_>) -> Result<()> {
        let challenge = client.execute_command(b"AUTH CRAM-MD5\r\n", &[334])?;
        let challenge = php_value::base64::decode(challenge.get(4..).unwrap_or_default());
        let mut message = client.get_username().into_bytes();
        message.push(b' ');
        message.extend_from_slice(
            get_response(client.get_password().as_bytes(), &challenge)?.as_bytes(),
        );
        let command = format!("{}\r\n", php_value::base64::encode(&message));
        client.execute_command(command.as_bytes(), &[235])?;
        Ok(())
    }
}
