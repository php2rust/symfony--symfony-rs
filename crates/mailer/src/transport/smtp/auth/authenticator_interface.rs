//! Port of Symfony\Component\Mailer\Transport\Smtp\Auth\AuthenticatorInterface.php:
//! an SMTP authentication mechanism.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/Auth/AuthenticatorInterface.php

use crate::exception::Result;
use crate::transport::smtp::esmtp_transport::EsmtpClient;

/// `interface AuthenticatorInterface`.
pub trait AuthenticatorInterface: Send + Sync {
    /// `authenticate($client)`: runs the exchange.
    ///
    /// # Errors
    ///
    /// The `UnexpectedResponseException` when the server refuses, and the
    /// stream's errors.
    fn authenticate(&self, client: &mut EsmtpClient<'_>) -> Result<()>;

    /// `getAuthKeyword()`: the name in the server's `AUTH` capability.
    fn get_auth_keyword(&self) -> &'static str;
}
