//! Port of Symfony\Component\Security\Http\RememberMe\RememberMeHandlerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http RememberMe/RememberMeHandlerInterface.php

use symfony_security_core::Error;
use symfony_security_core::user::UserRef;

use super::RememberMeDetails;

/// `interface RememberMeHandlerInterface`: handles creating and
/// validating remember-me cookies.
pub trait RememberMeHandlerInterface: Send + Sync {
    /// `createRememberMeCookie($user)`: creates a remember-me cookie, which
    /// the `ResponseListener` sends.
    ///
    /// # Errors
    ///
    /// What the handler's collaborators throw.
    fn create_remember_me_cookie(&self, user: &UserRef) -> Result<(), Error>;

    /// `consumeRememberMeCookie($rememberMeDetails)`: validates the cookie
    /// and gives its user; the handler may update the cookie.
    ///
    /// # Errors
    ///
    /// `AuthenticationException` for an invalid cookie.
    fn consume_remember_me_cookie(
        &self,
        remember_me_details: &RememberMeDetails,
    ) -> Result<UserRef, Error>;

    /// `clearRememberMeCookie()`: clears the cookie and the data the
    /// handler keeps for it.
    ///
    /// # Errors
    ///
    /// What the handler's collaborators throw.
    fn clear_remember_me_cookie(&self) -> Result<(), Error>;

    /// The handler as `Any`, for `$handler instanceof <a handler class>` (a
    /// handler that gives `None` is of no other class).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }
}
