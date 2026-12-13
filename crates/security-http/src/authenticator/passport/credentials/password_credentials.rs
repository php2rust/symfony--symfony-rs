//! Port of Symfony\Component\Security\Http\Authenticator\Passport\Credentials\PasswordCredentials.php:
//! a plaintext password, checked against the user's hashed one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Passport/Credentials/PasswordCredentials.php

use std::fmt;
use std::sync::{Mutex, PoisonError};

use symfony_security_core::exception::{Class, Error};

use super::CredentialsInterface;
use crate::authenticator::passport::badge::BadgeInterface;

/// `PasswordCredentials::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Credentials\\PasswordCredentials";

/// `PasswordCredentials`: the password (`None` once resolved) and
/// whether it was checked.
pub struct PasswordCredentials(Mutex<(Option<String>, bool)>);

impl fmt::Debug for PasswordCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordCredentials")
            .finish_non_exhaustive()
    }
}

impl PasswordCredentials {
    /// `new PasswordCredentials($password)`.
    pub fn new(password: impl Into<String>) -> Self {
        Self(Mutex::new((Some(password.into()), false)))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, (Option<String>, bool)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getPassword()`.
    ///
    /// # Errors
    ///
    /// `LogicException` once another listener verified the credentials.
    pub fn get_password(&self) -> Result<String, Error> {
        self.lock().0.clone().ok_or_else(|| {
            Error::new(
                Class::Logic,
                "The credentials are erased as another listener already verified these credentials.",
            )
        })
    }

    /// `markResolved()`: the password is forgotten.
    pub fn mark_resolved(&self) {
        *self.lock() = (None, true);
    }
}

impl BadgeInterface for PasswordCredentials {
    fn class(&self) -> &str {
        CLASS
    }

    fn is_resolved(&self) -> bool {
        self.lock().1
    }
}

impl CredentialsInterface for PasswordCredentials {}
