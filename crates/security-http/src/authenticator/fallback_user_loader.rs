//! Port of Symfony\Component\Security\Http\Authenticator\FallbackUserLoader.php:
//! a user loader that an access token authenticator with a user provider
//! replaces by the provider.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/FallbackUserLoader.php
//!
//! A badge made with it ([`UserBadge::with_fallback_loader`]) knows that
//! its loader is a fallback, as PHP's `instanceof FallbackUserLoader`
//! does.
//!
//! [`UserBadge::with_fallback_loader`]: super::passport::badge::UserBadge::with_fallback_loader

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_security_core::Error;
use symfony_security_core::user::UserRef;

use super::passport::badge::user_badge::UserLoader;

/// `final class FallbackUserLoader`.
#[derive(Clone)]
pub struct FallbackUserLoader {
    inner: UserLoader,
}

impl FallbackUserLoader {
    /// `new FallbackUserLoader($inner)`.
    pub fn new(
        inner: impl Fn(&str, Option<&PhpArray>) -> Result<Option<UserRef>, Error>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            inner: Arc::new(inner),
        }
    }

    /// `__invoke(...$args)`.
    ///
    /// # Errors
    ///
    /// What the inner loader throws.
    pub fn invoke(
        &self,
        identifier: &str,
        attributes: Option<&PhpArray>,
    ) -> Result<Option<UserRef>, Error> {
        (self.inner)(identifier, attributes)
    }

    /// The loader to call.
    pub fn into_inner(self) -> UserLoader {
        self.inner
    }
}
