//! Port of Symfony\Component\Mailer\Transport\Smtp\Auth\LoginAuthenticator.php:
//! `AUTH LOGIN`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/Auth/LoginAuthenticator.php

use super::authenticator_interface::AuthenticatorInterface;
use crate::exception::Result;
use crate::transport::smtp::esmtp_transport::EsmtpClient;

/// `class LoginAuthenticator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LoginAuthenticator;

impl AuthenticatorInterface for LoginAuthenticator {
    fn get_auth_keyword(&self) -> &'static str {
        "LOGIN"
    }

    fn authenticate(&self, client: &mut EsmtpClient<'_>) -> Result<()> {
        client.execute_command(b"AUTH LOGIN\r\n", &[334])?;
        let username = format!(
            "{}\r\n",
            php2rs_compatibility_tools::value::base64::encode(client.get_username().as_bytes())
        );
        client.execute_command(username.as_bytes(), &[334])?;
        let password = format!(
            "{}\r\n",
            php2rs_compatibility_tools::value::base64::encode(client.get_password().as_bytes())
        );
        client.execute_command(password.as_bytes(), &[235])?;
        Ok(())
    }
}
