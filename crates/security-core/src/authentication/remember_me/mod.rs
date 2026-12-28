//! Port of Symfony\Component\Security\Core\Authentication\RememberMe: the
//! persistent remember-me tokens, their providers and verifiers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/RememberMe/PersistentTokenInterface.php Authentication/RememberMe/TokenProviderInterface.php Authentication/RememberMe/TokenVerifierInterface.php

pub mod cache_token_verifier;
pub mod in_memory_token_provider;
pub mod persistent_token;

use std::sync::Arc;

pub use cache_token_verifier::CacheTokenVerifier;
pub use in_memory_token_provider::InMemoryTokenProvider;
pub use persistent_token::PersistentToken;
use php2rs_compatibility_tools::value::datetime::DateTimeImmutable;

use crate::exception::Error;

/// A persistent token, shared as PHP shares objects.
pub type PersistentTokenRef = Arc<dyn PersistentTokenInterface>;

/// `interface PersistentTokenInterface`: a remember-me token kept on the
/// server.
pub trait PersistentTokenInterface: Send + Sync + std::fmt::Debug {
    /// `getSeries()`.
    fn get_series(&self) -> &str;

    /// `getTokenValue()`.
    fn get_token_value(&self) -> &str;

    /// `getLastUsed()`: the time the token was last used, a new `DateTime`
    /// each call.
    fn get_last_used(&self) -> DateTimeImmutable;

    /// `getUserIdentifier()`: the identifier used to authenticate (e.g. the
    /// user's email address or username).
    fn get_user_identifier(&self) -> &str;
}

/// `interface TokenProviderInterface`: where persistent tokens are kept.
pub trait TokenProviderInterface: Send + Sync {
    /// `loadTokenBySeries($series)`: the active token of the series.
    ///
    /// # Errors
    ///
    /// `TokenNotFoundException` when there is none.
    fn load_token_by_series(&self, series: &str) -> Result<PersistentTokenRef, Error>;

    /// `deleteTokenBySeries($series)`: deletes all tokens of the series.
    ///
    /// # Errors
    ///
    /// What the storage gives.
    fn delete_token_by_series(&self, series: &str) -> Result<(), Error>;

    /// `updateToken($series, $tokenValue, $lastUsed)`.
    ///
    /// # Errors
    ///
    /// `TokenNotFoundException` when the series has no token.
    fn update_token(
        &self,
        series: &str,
        token_value: &str,
        last_used: &DateTimeImmutable,
    ) -> Result<(), Error>;

    /// `createNewToken($token)`.
    ///
    /// # Errors
    ///
    /// What the storage gives.
    fn create_new_token(&self, token: PersistentTokenRef) -> Result<(), Error>;

    /// `$provider instanceof TokenVerifierInterface`: the provider as one,
    /// when it is.
    fn as_token_verifier(&self) -> Option<&dyn TokenVerifierInterface> {
        None
    }

    /// The provider as `Any`, for `$provider instanceof <a provider
    /// class>` (a provider that gives `None` is of no other class).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }
}

/// `interface TokenVerifierInterface`: checks a token value against a
/// stored token, e.g. to accept slightly outdated tokens.
pub trait TokenVerifierInterface: Send + Sync {
    /// `verifyToken($token, $tokenValue)`.
    ///
    /// # Errors
    ///
    /// What the storage gives.
    fn verify_token(
        &self,
        token: &dyn PersistentTokenInterface,
        token_value: &str,
    ) -> Result<bool, Error>;

    /// `updateExistingToken($token, $tokenValue, $lastUsed)`.
    ///
    /// # Errors
    ///
    /// What the storage gives.
    fn update_existing_token(
        &self,
        token: &dyn PersistentTokenInterface,
        token_value: &str,
        last_used: &DateTimeImmutable,
    ) -> Result<(), Error>;
}
