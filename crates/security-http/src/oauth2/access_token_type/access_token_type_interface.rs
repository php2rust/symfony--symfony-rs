//! Port of Symfony\Component\Security\Http\OAuth2\AccessTokenType\AccessTokenTypeInterface.php:
//! the type of access token that a client asks for, and knows how to use
//! (RFC 6749, Section 7.1).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/AccessTokenType/AccessTokenTypeInterface.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_http_client::contracts::Response;
use symfony_security_core::Error;

/// `interface AccessTokenTypeInterface`.
pub trait AccessTokenTypeInterface: Send + Sync {
    /// `getTokenType()`: the `token_type` this type understands.
    fn get_token_type(&self) -> &'static str;

    /// `checkTokenResponse($tokenResponse)`: checks what the token endpoint
    /// answered before any of it is used.
    ///
    /// # Errors
    ///
    /// `AuthenticationException` when the response holds no token that this
    /// type can use.
    fn check_token_response(&self, token_response: &PhpArray) -> Result<(), Error>;

    /// `prepareTokenRequest($url, $options)`: the options of a request made
    /// to the authorization server itself.
    ///
    /// # Errors
    ///
    /// What signing a proof gives.
    fn prepare_token_request(&self, url: &str, options: PhpArray) -> Result<PhpArray, Error>;

    /// `presentToken($accessToken, $method, $url, $options)`: the options of
    /// a request that presents the access token to a protected resource.
    ///
    /// # Errors
    ///
    /// What signing a proof gives.
    fn present_token(
        &self,
        access_token: &str,
        method: &str,
        url: &str,
        options: PhpArray,
    ) -> Result<PhpArray, Error>;

    /// `onResponse($response, $url)`: reads what the response named, and says
    /// whether the request is to be made again.
    ///
    /// # Errors
    ///
    /// The HTTP client's exception when the headers cannot be read.
    fn on_response(&self, response: &Response, url: &str) -> Result<bool, Error>;
}
