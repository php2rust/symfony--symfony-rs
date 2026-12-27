//! Port of Symfony\Component\Security\Http\Authenticator\Passport\Badge\AuthenticationMethodBadge.php:
//! states which authentication methods the authenticator verified for this
//! attempt. `AuthenticationProofsListener` records them on the token, with
//! the moment the attempt succeeded; without this badge, the proof of an
//! interactive login is recorded under `UNSPECIFIED`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Passport/Badge/AuthenticationMethodBadge.php

use symfony_security_core::Error;
use symfony_security_core::authentication::authentication_method::PASSWORD;

use super::BadgeInterface;

/// `AuthenticationMethodBadge::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\AuthenticationMethodBadge";

/// `AuthenticationMethodBadge`.
#[derive(Debug, Clone)]
pub struct AuthenticationMethodBadge {
    /// `$methods`: each method once.
    pub methods: Vec<String>,
}

impl AuthenticationMethodBadge {
    /// `new AuthenticationMethodBadge(...$methods)`: the values of
    /// [`authentication_method`](symfony_security_core::authentication::authentication_method),
    /// at least one.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` without a method.
    pub fn new<S: Into<String>>(methods: impl IntoIterator<Item = S>) -> Result<Self, Error> {
        let mut unique: Vec<String> = Vec::new();
        for method in methods {
            let method = method.into();
            if !unique.contains(&method) {
                unique.push(method);
            }
        }
        if unique.is_empty() {
            return Err(Error::php(
                "InvalidArgumentException",
                "At least one authentication method is required.",
            ));
        }
        Ok(Self { methods: unique })
    }

    /// `new AuthenticationMethodBadge(AuthenticationMethod::PASSWORD)`.
    pub fn password() -> Self {
        Self {
            methods: vec![PASSWORD.to_owned()],
        }
    }
}

impl BadgeInterface for AuthenticationMethodBadge {
    fn class(&self) -> &str {
        CLASS
    }

    fn is_resolved(&self) -> bool {
        true
    }
}
