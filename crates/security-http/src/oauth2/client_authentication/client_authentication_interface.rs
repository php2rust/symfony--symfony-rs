//! Port of Symfony\Component\Security\Http\OAuth2\ClientAuthentication\ClientAuthenticationInterface.php:
//! how an OAuth 2.0 client authenticates itself at the token endpoint.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/ClientAuthentication/ClientAuthenticationInterface.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_security_core::Error;

/// `interface ClientAuthenticationInterface`.
pub trait ClientAuthenticationInterface: Send + Sync {
    /// `authenticate($clientId, $tokenEndpoint, $options)`: applies the
    /// client authentication to the HTTP client options that a token
    /// endpoint request is about to be made with (its body is under `body`),
    /// and gives the options to use instead.
    ///
    /// # Errors
    ///
    /// What the method refuses, or what signing an assertion gives.
    fn authenticate(
        &self,
        client_id: &str,
        token_endpoint: &str,
        options: PhpArray,
    ) -> Result<PhpArray, Error>;

    /// `getMethod()`: the RFC 7591, Section 2 name of the method, such as
    /// `client_secret_basic`. An implementation that authenticates with
    /// nothing must return exactly `none`: a public client can turn off
    /// neither PKCE nor the check of the ID token's signature.
    fn get_method(&self) -> &str;
}
