//! Port of Symfony\Component\Security\Http\Authenticator\Passport\Badge\PasswordUpgradeBadge.php:
//! the plaintext password, kept for a hash upgrade after login.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Passport/Badge/PasswordUpgradeBadge.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use symfony_security_core::exception::{Class, Error};
use symfony_security_core::user::password_upgrader_interface::PasswordUpgraderInterface;

use super::BadgeInterface;

/// `PasswordUpgradeBadge::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\PasswordUpgradeBadge";

/// `PasswordUpgradeBadge`.
pub struct PasswordUpgradeBadge {
    plaintext_password: Mutex<Option<String>>,
    password_upgrader: Option<Arc<dyn PasswordUpgraderInterface>>,
}

impl fmt::Debug for PasswordUpgradeBadge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordUpgradeBadge")
            .finish_non_exhaustive()
    }
}

impl PasswordUpgradeBadge {
    /// `new PasswordUpgradeBadge($plaintextPassword, $passwordUpgrader)`.
    pub fn new(
        plaintext_password: impl Into<String>,
        password_upgrader: Option<Arc<dyn PasswordUpgraderInterface>>,
    ) -> Self {
        Self {
            plaintext_password: Mutex::new(Some(plaintext_password.into())),
            password_upgrader,
        }
    }

    /// `getAndErasePlaintextPassword()`.
    ///
    /// # Errors
    ///
    /// `LogicException` when another listener already used the badge.
    pub fn get_and_erase_plaintext_password(&self) -> Result<String, Error> {
        self.plaintext_password
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .ok_or_else(|| {
                Error::new(
                    Class::Logic,
                    "The password is erased as another listener already used this badge.",
                )
            })
    }

    /// `getPasswordUpgrader()`.
    pub fn get_password_upgrader(&self) -> Option<&Arc<dyn PasswordUpgraderInterface>> {
        self.password_upgrader.as_ref()
    }
}

impl BadgeInterface for PasswordUpgradeBadge {
    fn class(&self) -> &str {
        CLASS
    }

    fn is_resolved(&self) -> bool {
        true
    }
}
