//! Port of Symfony\Component\Security\Http\Exception\OidcInvalidGrantException.php:
//! thrown when an OIDC provider answers a token request with
//! `invalid_grant` (RFC 6749, Section 5.2).
//!
//! It is the one token endpoint error a caller has to tell apart from every
//! other failure: the grant is gone for good, where an unreachable provider
//! or a server error only means the request can be tried again.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Exception/OidcInvalidGrantException.php

use symfony_security_core::Error;
use symfony_security_core::exception::Class;

use crate::login_link::exception::subclass;

/// `OidcInvalidGrantException::class`.
pub const OIDC_INVALID_GRANT_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Http\\Exception\\OidcInvalidGrantException";

/// `new OidcInvalidGrantException($message, 0, $previous)`.
pub fn oidc_invalid_grant(message: &str, previous: Option<Error>) -> Error {
    subclass(
        OIDC_INVALID_GRANT_EXCEPTION,
        Class::Authentication,
        &[],
        Some("The OIDC provider rejected the grant."),
        message,
        previous,
    )
}
