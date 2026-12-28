//! Port of Symfony\Component\Mailer\Transport\Smtp\Auth\PlainAuthenticator.php:
//! `AUTH PLAIN`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/Auth/PlainAuthenticator.php

use super::authenticator_interface::AuthenticatorInterface;
use crate::exception::Result;
use crate::transport::smtp::esmtp_transport::EsmtpClient;

/// `class PlainAuthenticator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PlainAuthenticator;

impl AuthenticatorInterface for PlainAuthenticator {
    fn get_auth_keyword(&self) -> &'static str {
        "PLAIN"
    }

    fn authenticate(&self, client: &mut EsmtpClient<'_>) -> Result<()> {
        let username = client.get_username();
        let credentials = format!("{username}\0{username}\0{}", client.get_password());
        let command = format!(
            "AUTH PLAIN {}\r\n",
            php2rs_compatibility_tools::value::base64::encode(credentials.as_bytes())
        );
        client.execute_command(command.as_bytes(), &[235])?;
        Ok(())
    }
}
