//! Port of Symfony\Component\Security\Core\User\PasswordUpgraderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/PasswordUpgraderInterface.php

use super::user_interface::UserRef;
use crate::exception::Error;

/// `interface PasswordUpgraderInterface`: a user provider that can store
/// a better hash of a user's password.
pub trait PasswordUpgraderInterface: Send + Sync {
    /// `upgradePassword($user, $newHashedPassword)`: persists the new
    /// password in the user storage and updates the user. It may do
    /// nothing, or fail without throwing.
    ///
    /// # Errors
    ///
    /// `UnsupportedUserException` if the implementation does not support
    /// the user.
    fn upgrade_password(&self, user: &UserRef, new_hashed_password: &str) -> Result<(), Error>;
}
