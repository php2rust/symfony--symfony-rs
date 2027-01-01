//! Port of Symfony\Component\Security\Core\User\UserProviderInterface.php,
//! with `AttributesBasedUserProviderInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/UserProviderInterface.php User/AttributesBasedUserProviderInterface.php

use php2rs_compatibility_tools::value::PhpArray;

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
    #[expect(
        clippy::unnecessary_literal_bound,
        reason = "a provider of an application knows its class only at run time"
    )]
    fn class(&self) -> &str {
        "UserProviderInterface@anonymous"
    }

    /// `$provider instanceof PasswordUpgraderInterface`: the provider as
    /// one, when it is.
    fn as_password_upgrader(&self) -> Option<&dyn PasswordUpgraderInterface> {
        None
    }

    /// `$provider instanceof AttributesBasedUserProviderInterface`: the
    /// provider as one, when it is.
    fn as_attributes_based(&self) -> Option<&dyn AttributesBasedUserProviderInterface> {
        None
    }
}

/// `interface AttributesBasedUserProviderInterface`: a provider whose
/// `loadUserByIdentifier()` also takes the attributes the authenticator
/// gave (e.g. the claims of an access token).
pub trait AttributesBasedUserProviderInterface: UserProviderInterface {
    /// `loadUserByIdentifier($identifier, $attributes)`.
    ///
    /// # Errors
    ///
    /// `UserNotFoundException` when no user has this identifier.
    fn load_user_by_identifier_with_attributes(
        &self,
        identifier: &str,
        attributes: &PhpArray,
    ) -> Result<UserRef, Error>;
}
