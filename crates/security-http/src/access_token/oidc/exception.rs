//! Port of Symfony\Component\Security\Http\AccessToken\Oidc\Exception\*.php:
//! the authentication exceptions of the OIDC token handlers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/Oidc/Exception/InvalidSignatureException.php AccessToken/Oidc/Exception/MissingClaimException.php

use symfony_security_core::Error;
use symfony_security_core::exception::{Class, Subclass};

/// `InvalidSignatureException::class`.
pub const INVALID_SIGNATURE_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\Exception\\InvalidSignatureException";

/// `MissingClaimException::class`.
pub const MISSING_CLAIM_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\Exception\\MissingClaimException";

fn authentication_subclass(name: &'static str, message_key: &'static str, message: &str) -> Error {
    Error::new(
        Class::Subclass(Box::new(Subclass {
            name,
            parent: Class::Authentication,
            interfaces: &[],
            message_key: Some(message_key),
        })),
        message,
    )
}

/// `new InvalidSignatureException()` (message key `Invalid token
/// signature.`).
pub fn invalid_signature() -> Error {
    authentication_subclass(INVALID_SIGNATURE_EXCEPTION, "Invalid token signature.", "")
}

/// `new MissingClaimException($message)` (message key `Missing claim.`).
pub fn missing_claim(message: &str) -> Error {
    authentication_subclass(MISSING_CLAIM_EXCEPTION, "Missing claim.", message)
}
