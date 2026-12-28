//! Port of Symfony\Component\Security\Core\User\ChainUserProvider.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/ChainUserProvider.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;

use super::password_upgrader_interface::PasswordUpgraderInterface;
use super::user_interface::UserRef;
use super::user_provider_interface::{AttributesBasedUserProviderInterface, UserProviderInterface};
use crate::exception::{Class, Error};

/// A provider of the chain, shared as PHP shares objects.
pub type UserProviderRef = Arc<dyn UserProviderInterface>;

/// `class ChainUserProvider`: calls its providers in turn until one can
/// handle the request.
pub struct ChainUserProvider {
    providers: Vec<UserProviderRef>,
}

impl std::fmt::Debug for ChainUserProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChainUserProvider")
            .field("providers", &self.providers.len())
            .finish()
    }
}

impl ChainUserProvider {
    /// `new ChainUserProvider($providers)`: an array or any iterable.
    pub fn new(providers: impl IntoIterator<Item = UserProviderRef>) -> Self {
        Self {
            providers: providers.into_iter().collect(),
        }
    }

    /// `getProviders()`.
    pub fn get_providers(&self) -> Vec<UserProviderRef> {
        self.providers.clone()
    }

    /// `new UserNotFoundException(...)` with `setUserIdentifier()`.
    fn user_not_found(message: String, identifier: &str) -> Error {
        Error::new(Class::UserNotFound(Some(identifier.to_owned())), message)
    }
}

impl UserProviderInterface for ChainUserProvider {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Core\\User\\ChainUserProvider"
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        self.load_user_by_identifier_with_attributes(identifier, &PhpArray::new())
    }

    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        let mut supported_user_found = false;

        for provider in &self.providers {
            if !provider.supports_class(user.class()) {
                continue;
            }
            match provider.refresh_user(user) {
                Ok(user) => return Ok(user),
                Err(e) if e.is_a("UnsupportedUserException") => {
                    // try next one
                }
                Err(e) if e.is_a("UserNotFoundException") => {
                    supported_user_found = true;
                    // try next one
                }
                Err(e) => return Err(e),
            }
        }

        if supported_user_found {
            let username = user.get_user_identifier();
            return Err(Self::user_not_found(
                format!("There is no user with name \"{username}\"."),
                &username,
            ));
        }

        Err(Error::new(
            Class::UnsupportedUser,
            format!(
                "There is no user provider for user \"{}\". Shouldn't the \"supportsClass()\" method of your user provider return true for this classname?",
                user.class()
            ),
        ))
    }

    fn supports_class(&self, class: &str) -> bool {
        self.providers
            .iter()
            .any(|provider| provider.supports_class(class))
    }

    fn as_password_upgrader(&self) -> Option<&dyn PasswordUpgraderInterface> {
        Some(self)
    }

    fn as_attributes_based(&self) -> Option<&dyn AttributesBasedUserProviderInterface> {
        Some(self)
    }
}

impl AttributesBasedUserProviderInterface for ChainUserProvider {
    fn load_user_by_identifier_with_attributes(
        &self,
        identifier: &str,
        attributes: &PhpArray,
    ) -> Result<UserRef, Error> {
        for provider in &self.providers {
            let result = match provider.as_attributes_based() {
                Some(provider) => {
                    provider.load_user_by_identifier_with_attributes(identifier, attributes)
                }
                None => provider.load_user_by_identifier(identifier),
            };
            match result {
                Err(e) if e.is_a("UserNotFoundException") => {
                    // try next one
                }
                result => return result,
            }
        }

        Err(Self::user_not_found(
            format!("There is no user with identifier \"{identifier}\"."),
            identifier,
        ))
    }
}

impl PasswordUpgraderInterface for ChainUserProvider {
    fn upgrade_password(&self, user: &UserRef, new_hashed_password: &str) -> Result<(), Error> {
        for provider in &self.providers {
            if let Some(upgrader) = provider.as_password_upgrader() {
                match upgrader.upgrade_password(user, new_hashed_password) {
                    Err(e) if e.is_a("UnsupportedUserException") => {
                        // ignore: password upgrades are opportunistic
                    }
                    result => result?,
                }
            }
        }
        Ok(())
    }
}
