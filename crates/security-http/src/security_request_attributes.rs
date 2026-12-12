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
}
