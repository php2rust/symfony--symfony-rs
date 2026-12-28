//! Port of Symfony\Component\Security\Http\Authenticator\Passport\Badge\UserBadge.php:
//! the user identifier of a passport, and the loader that turns it into
//! the user.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Passport/Badge/UserBadge.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::PhpArray;
use symfony_security_core::exception::{Class, Error};
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::BadgeInterface;
use crate::authenticator::fallback_user_loader::FallbackUserLoader;

/// `UserBadge::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\UserBadge";

/// `UserProviderListener::class`, named in the missing-loader message.
const USER_PROVIDER_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\UserProviderListener";

/// A user loader: the identifier and the badge's attributes (when it has
/// some) give the user, or `None` when there is none.
pub type UserLoader =
    Arc<dyn Fn(&str, Option<&PhpArray>) -> Result<Option<UserRef>, Error> + Send + Sync>;

/// `$userProvider->loadUserByIdentifier(...)`: the badge's attributes reach
/// the provider that takes them (`AttributesBasedUserProviderInterface`).
pub(crate) fn loader_of_provider(provider: Arc<dyn UserProviderInterface>) -> UserLoader {
    Arc::new(move |identifier, attributes| {
        match (attributes, provider.as_attributes_based()) {
            (Some(attributes), Some(provider)) => {
                provider.load_user_by_identifier_with_attributes(identifier, attributes)
            }
            _ => provider.load_user_by_identifier(identifier),
        }
        .map(Some)
    })
}

/// An identifier normalizer.
pub type IdentifierNormalizer = Arc<dyn Fn(&str) -> String + Send + Sync>;

struct State {
    user_identifier: String,
    user_loader: Option<UserLoader>,
    /// The object of a `[$provider, 'loadUserByIdentifier']` or
    /// `$provider->loadUserByIdentifier(...)` loader (its closure `$this`).
    user_loader_provider: Option<Arc<dyn UserProviderInterface>>,
    /// Whether the loader is a `FallbackUserLoader`.
    fallback_user_loader: bool,
    user: Option<UserRef>,
    identifier_normalizer: Option<IdentifierNormalizer>,
}

/// `UserBadge`.
pub struct UserBadge {
    state: Mutex<State>,
    attributes: Option<PhpArray>,
}

impl fmt::Debug for UserBadge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UserBadge")
            .field("user_identifier", &self.lock().user_identifier)
            .finish_non_exhaustive()
    }
}

impl UserBadge {
    /// `UserBadge::MAX_USERNAME_LENGTH`.
    pub const MAX_USERNAME_LENGTH: usize = 4096;

    /// `new UserBadge($userIdentifier, $userLoader, $attributes,
    /// $identifierNormalizer)`.
    ///
    /// # Errors
    ///
    /// `BadCredentialsException` for an empty or too long identifier.
    pub fn new(
        user_identifier: &str,
        user_loader: Option<UserLoader>,
        attributes: Option<PhpArray>,
        identifier_normalizer: Option<IdentifierNormalizer>,
    ) -> Result<Self, Error> {
        validate_user_identifier(user_identifier)?;
        Ok(Self {
            state: Mutex::new(State {
                user_identifier: user_identifier.to_owned(),
                user_loader,
                user_loader_provider: None,
                fallback_user_loader: false,
                user: None,
                identifier_normalizer,
            }),
            attributes,
        })
    }

    /// A badge with a loader.
    ///
    /// # Errors
    ///
    /// See [`Self::new`].
    pub fn with_loader(
        user_identifier: &str,
        loader: impl Fn(&str, Option<&PhpArray>) -> Result<Option<UserRef>, Error>
        + Send
        + Sync
        + 'static,
    ) -> Result<Self, Error> {
        Self::new(user_identifier, Some(Arc::new(loader)), None, None)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getUserIdentifier()`: normalized on first call.
    ///
    /// # Errors
    ///
    /// `BadCredentialsException` when the normalized identifier is empty
    /// or too long.
    pub fn get_user_identifier(&self) -> Result<String, Error> {
        let identifier_normalizer = self.lock().identifier_normalizer.take();
        if let Some(normalize) = identifier_normalizer {
            let current = self.lock().user_identifier.clone();
            let normalized = normalize(&current);
            self.lock().user_identifier.clone_from(&normalized);
            validate_user_identifier(&normalized)?;
        }
        Ok(self.lock().user_identifier.clone())
    }

    /// `getAttributes()`.
    pub fn get_attributes(&self) -> Option<&PhpArray> {
        self.attributes.as_ref()
    }

    /// `getUser()`: loaded once.
    ///
    /// # Errors
    ///
    /// `\LogicException` without a loader, `UserNotFoundException` when
    /// the loader finds none, or what the loader throws.
    pub fn get_user(&self) -> Result<UserRef, Error> {
        let cached = self.lock().user.clone();
        if let Some(user) = cached {
            return Ok(user);
        }

        let Some(loader) = self.lock().user_loader.clone() else {
            return Err(Error::php(
                "LogicException",
                format!(
                    "No user loader is configured, did you forget to register the \"{USER_PROVIDER_LISTENER}\" listener?"
                ),
            ));
        };

        let identifier = self.get_user_identifier()?;
        let Some(user) = loader(&identifier, self.get_attributes())? else {
            return Err(Error::new(Class::UserNotFound(Some(identifier)), ""));
        };

        self.lock().user = Some(user.clone());
        Ok(user)
    }

    /// `getUserLoader()`.
    pub fn get_user_loader(&self) -> Option<UserLoader> {
        self.lock().user_loader.clone()
    }

    /// `setUserLoader($userLoader)`.
    pub fn set_user_loader(&self, user_loader: UserLoader) {
        let mut state = self.lock();
        state.user_loader = Some(user_loader);
        state.user_loader_provider = None;
        state.fallback_user_loader = false;
    }

    /// `new UserBadge($userIdentifier, new FallbackUserLoader($inner))`:
    /// a badge whose loader is a fallback, which an access token
    /// authenticator with a user provider replaces.
    ///
    /// # Errors
    ///
    /// See [`Self::new`].
    pub fn with_fallback_loader(
        user_identifier: &str,
        loader: FallbackUserLoader,
    ) -> Result<Self, Error> {
        let badge = Self::new(user_identifier, Some(loader.into_inner()), None, None)?;
        badge.lock().fallback_user_loader = true;
        Ok(badge)
    }

    /// `new UserBadge($userIdentifier, new FallbackUserLoader($inner),
    /// $attributes)`.
    ///
    /// # Errors
    ///
    /// See [`Self::new`].
    pub fn with_fallback_loader_and_attributes(
        user_identifier: &str,
        loader: FallbackUserLoader,
        attributes: Option<PhpArray>,
    ) -> Result<Self, Error> {
        let badge = Self::new(user_identifier, Some(loader.into_inner()), attributes, None)?;
        badge.lock().fallback_user_loader = true;
        Ok(badge)
    }

    /// `$userBadge->getUserLoader() instanceof FallbackUserLoader`.
    pub fn has_fallback_user_loader(&self) -> bool {
        self.lock().fallback_user_loader
    }

    /// `setUserLoader($userProvider->loadUserByIdentifier(...))`: the
    /// provider's `loadUserByIdentifier()` as the loader.
    pub fn set_user_loader_provider(&self, user_provider: Arc<dyn UserProviderInterface>) {
        let mut state = self.lock();
        state.user_loader = Some(loader_of_provider(Arc::clone(&user_provider)));
        state.user_loader_provider = Some(user_provider);
        state.fallback_user_loader = false;
    }

    /// The provider whose `loadUserByIdentifier()` is the loader, when it
    /// is one (`$userLoader[0]`, or the closure's `$this`).
    pub fn get_user_loader_provider(&self) -> Option<Arc<dyn UserProviderInterface>> {
        self.lock().user_loader_provider.clone()
    }
}

impl BadgeInterface for UserBadge {
    fn class(&self) -> &str {
        CLASS
    }

    fn is_resolved(&self) -> bool {
        true
    }
}

fn validate_user_identifier(user_identifier: &str) -> Result<(), Error> {
    if user_identifier.is_empty() {
        return Err(Error::new(Class::BadCredentials, "Empty user identifier."));
    }

    if user_identifier.len() > UserBadge::MAX_USERNAME_LENGTH {
        return Err(Error::new(Class::BadCredentials, "Username too long."));
    }
    Ok(())
}
