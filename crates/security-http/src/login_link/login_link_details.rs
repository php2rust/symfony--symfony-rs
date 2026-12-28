//! Port of Symfony\Component\Security\Http\LoginLink\LoginLinkDetails.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http LoginLink/LoginLinkDetails.php

use std::fmt;

use php2rs_compatibility_tools::value::datetime::DateTimeImmutable;

/// `class LoginLinkDetails`: the URL of a login link and when it expires.
#[derive(Debug, Clone)]
pub struct LoginLinkDetails {
    url: String,
    expires_at: DateTimeImmutable,
}

impl LoginLinkDetails {
    /// `new LoginLinkDetails($url, $expiresAt)`.
    pub fn new(url: impl Into<String>, expires_at: DateTimeImmutable) -> Self {
        Self {
            url: url.into(),
            expires_at,
        }
    }

    /// `getUrl()`.
    pub fn get_url(&self) -> &str {
        &self.url
    }

    /// `getExpiresAt()`.
    pub fn get_expires_at(&self) -> &DateTimeImmutable {
        &self.expires_at
    }
}

impl fmt::Display for LoginLinkDetails {
    /// `__toString()`: the URL.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.url)
    }
}
