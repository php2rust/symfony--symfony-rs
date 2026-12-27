//! Port of Symfony\Component\Security\Http\AccessToken\Dpop\Exception\InvalidDpopProofException.php:
//! thrown when the `DPoP` proof that a request carries is missing, unreadable, or
//! not a proof made for that request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/Dpop/Exception/InvalidDpopProofException.php

use symfony_security_core::Error;
use symfony_security_core::exception::Class;

use crate::login_link::exception::subclass;

/// `InvalidDpopProofException::class`.
pub const INVALID_DPOP_PROOF_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\Dpop\\Exception\\InvalidDpopProofException";

/// `new InvalidDpopProofException($message, 0, $previous)` (extends
/// `BadCredentialsException`).
pub fn invalid_dpop_proof(message: &str, previous: Option<Error>) -> Error {
    subclass(
        INVALID_DPOP_PROOF_EXCEPTION,
        Class::BadCredentials,
        &[],
        None,
        message,
        previous,
    )
}
