//! Port of Symfony\Component\Mailer\Transport\Smtp\Auth\XOAuth2Authenticator.php:
//! `AUTH XOAUTH2` (the password is the OAuth token).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/Auth/XOAuth2Authenticator.php

use super::authenticator_interface::AuthenticatorInterface;
use crate::exception::Result;
use crate::transport::smtp::esmtp_transport::EsmtpClient;

/// `class XOAuth2Authenticator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct XOAuth2Authenticator;

impl AuthenticatorInterface for XOAuth2Authenticator {
    fn get_auth_keyword(&self) -> &'static str {
        "XOAUTH2"
    }

    fn authenticate(&self, client: &mut EsmtpClient<'_>) -> Result<()> {
        let token = format!(
            "user={}\u{1}auth=Bearer {}\u{1}\u{1}",
            client.get_username(),
            client.get_password()
        );
        let command = format!(
            "AUTH XOAUTH2 {}\r\n",
            php2rs_compatibility_tools::value::base64::encode(token.as_bytes())
        );
        match client.execute_command(command.as_bytes(), &[235]) {
            // the server gives the reason of the error in a challenge, which
            // takes an empty response before the final reply
            Err(error)
                if error
                    .is_a("Symfony\\Component\\Mailer\\Exception\\UnexpectedResponseException")
                    && error.code() == 334 =>
            {
                client.execute_command(b"\r\n", &[235])?;
            }
            result => {
                result?;
            }
        }
        Ok(())
    }
}
