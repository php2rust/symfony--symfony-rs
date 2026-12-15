//! Port of Symfony\Component\Security\Core\User\MissingUserProvider.php: the
//! dummy user provider of a firewall that needs one but has none; its
//! constructor throws.
//!
//! No instance can exist (the constructor always throws). Its methods
//! throw `\BadMethodCallException` as PHP's do; `supportsClass()`, which
//! cannot throw here, answers `false`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/MissingUserProvider.php

use crate::Error;
use crate::user::user_interface::UserRef;
use crate::user::user_provider_interface::UserProviderInterface;

/// `MissingUserProvider::class`.
pub const MISSING_USER_PROVIDER: &str =
    "Symfony\\Component\\Security\\Core\\User\\MissingUserProvider";

/// `InvalidConfigurationException::class` (symfony/config's).
const INVALID_CONFIGURATION_EXCEPTION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";

/// `class MissingUserProvider implements UserProviderInterface`.
#[derive(Debug)]
pub struct MissingUserProvider {
    _private: (),
}

impl MissingUserProvider {
    /// `new MissingUserProvider($firewall)`.
    ///
    /// # Errors
    ///
    /// Always: the `InvalidConfigurationException` that says the
    /// firewall `firewall` has no user provider.
    pub fn new(firewall: &str) -> Result<Self, Error> {
        Err(Error::php(
            INVALID_CONFIGURATION_EXCEPTION,
            format!("\"{firewall}\" firewall requires a user provider but none was defined."),
        ))
    }
}

/// `throw new \BadMethodCallException()`.
fn bad_method_call() -> Error {
    Error::php("BadMethodCallException", "")
}

impl UserProviderInterface for MissingUserProvider {
    fn refresh_user(&self, _user: &UserRef) -> Result<UserRef, Error> {
        Err(bad_method_call())
    }

    fn supports_class(&self, _class: &str) -> bool {
        false
    }

    fn load_user_by_identifier(&self, _identifier: &str) -> Result<UserRef, Error> {
        Err(bad_method_call())
    }

    fn class(&self) -> &'static str {
        MISSING_USER_PROVIDER
    }
}
