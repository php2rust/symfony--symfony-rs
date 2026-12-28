//! Port of Symfony\Component\Security\Http\AccessToken\SenderConstraintInterface.php:
//! tells whether the request that presents an access token proves possession
//! of what the token is bound to.
//!
//! A bearer token is accepted from whoever holds it. A sender-constrained one
//! names a key or a certificate in its `cnf` claim (RFC 7800, Section 3.1),
//! and is accepted only from a request that proves possession of it: `DPoP`
//! does it with a signature over the request (RFC 9449), mutual TLS with the
//! certificate of the handshake (RFC 8705, Section 3).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/SenderConstraintInterface.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;

/// What `getChallenge()` gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Challenge {
    /// The authentication scheme.
    pub scheme: String,
    /// The parameters to add to the `WWW-Authenticate` header, which
    /// override those the authenticator builds.
    pub parameters: PhpArray,
}

impl Challenge {
    /// `$this->senderConstraint?->getChallenge($exception) ?? ['Bearer', []]`.
    pub(crate) fn of(
        sender_constraint: Option<&dyn SenderConstraintInterface>,
        exception: Option<&Error>,
    ) -> Self {
        sender_constraint.map_or_else(
            || Self {
                scheme: "Bearer".to_owned(),
                parameters: PhpArray::new(),
            },
            |constraint| constraint.get_challenge(exception),
        )
    }
}

/// `interface SenderConstraintInterface`.
pub trait SenderConstraintInterface: Send + Sync {
    /// `check($request, $accessToken, $claims)`. The claims are those the
    /// token handler read from the access token, the `cnf` of RFC 7800,
    /// Section 3.1 among them.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` when the request does not prove
    /// possession of what the token is bound to.
    fn check(
        &self,
        request: &RequestHandle,
        access_token: &str,
        claims: &PhpArray,
    ) -> Result<(), Throwable>;

    /// `getChallenge($exception)`: the authentication scheme the challenge
    /// of this firewall names, and the parameters this constraint adds to
    /// it. The exception is the failure being answered, `None` when the
    /// request carried no access token at all.
    fn get_challenge(&self, exception: Option<&Error>) -> Challenge;
}
