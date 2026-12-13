//! Port of Symfony\Component\Security\Core\User\UserProviderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/UserProviderInterface.php

use super::password_upgrader_interface::PasswordUpgraderInterface;
use super::user_interface::UserRef;
use crate::exception::Error;

/// `interface UserProviderInterface`.
pub trait UserProviderInterface: Send + Sync {
    /// `refreshUser($user)`.
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error>;

    /// `supportsClass($class)`.
    fn supports_class(&self, class: &str) -> bool;

    /// `loadUserByIdentifier($identifier)`.
    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error>;

    /// `$provider::class`, as logs name the provider.
    fn class(&self) -> &'static str {
        "UserProviderInterface@anonymous"
    }

    /// `$provider instanceof PasswordUpgraderInterface`: the provider as
    /// one, when it is.
    fn as_password_upgrader(&self) -> Option<&dyn PasswordUpgraderInterface> {
        None
    }
}
