//! Port of Symfony\Component\Security\Http\SecurityRequestAttributes.php:
//! the request attributes used along the security flow.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http SecurityRequestAttributes.php

/// `final class SecurityRequestAttributes`.
pub struct SecurityRequestAttributes;

impl SecurityRequestAttributes {
    /// `ACCESS_DENIED_ERROR`.
    pub const ACCESS_DENIED_ERROR: &'static str = "_security.403_error";
    /// `AUTHENTICATION_ERROR`.
    pub const AUTHENTICATION_ERROR: &'static str = "_security.last_error";
    /// `LAST_USERNAME`.
    pub const LAST_USERNAME: &'static str = "_security.last_username";
    /// `UNSUPPORTED_REASONS`: holds an
    /// [`UnsupportedReasons`](crate::authenticator::debug::UnsupportedReasons)
    /// collector while an authenticator's `supports()` runs, when the
    /// profiler is enabled.
    pub const UNSUPPORTED_REASONS: &'static str = "_security.unsupported_reasons";
    /// `RE_AUTHENTICATION_ATTRIBUTE`: holds the denied security attribute
    /// while a re-authentication entry point starts a re-authentication,
    /// so that an entry point that asks the same question in several ways
    /// knows which one was asked. An entry point that answers with a
    /// redirect stores it in the session under the same key, for the page
    /// it sends the user to.
    pub const RE_AUTHENTICATION_ATTRIBUTE: &'static str = "_security.re_authentication_attribute";
}
