//! Port of Symfony\Component\Security\Http\Authenticator\Oidc\OidcClientInterface.php:
//! the requests of a client to an `OpenID` Connect provider.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Oidc/OidcClientInterface.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_http_client::contracts::Response;
use symfony_security_core::Error;

/// `interface OidcClientInterface`.
pub trait OidcClientInterface: Send + Sync {
    /// `request($endpoint, $body, $options)`: posts to an endpoint of the
    /// provider, named by its member of the discovery document, with the
    /// `client_id` and the client authentication added.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` when the endpoint is not announced, or
    /// what the HTTP client throws.
    fn request(
        &self,
        endpoint: &str,
        body: &PhpArray,
        options: PhpArray,
    ) -> Result<Response, Error>;

    /// `exchangeCode($code, $redirectUri, $codeVerifier)`: the token
    /// response for an authorization code.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` when the request fails.
    fn exchange_code(
        &self,
        code: &str,
        redirect_uri: &str,
        code_verifier: Option<&str>,
    ) -> Result<PhpArray, Error>;

    /// `refreshToken($refreshToken, $scopes)`: the token response for a
    /// refresh token (RFC 6749, Section 6).
    ///
    /// # Errors
    ///
    /// `OidcInvalidGrantException` when the provider no longer honors the
    /// refresh token; another `AuthenticationException` when the request
    /// fails for any other reason.
    fn refresh_token(&self, refresh_token: &str, scopes: &[&str]) -> Result<PhpArray, Error>;

    /// `fetchUserInfo($accessToken)`: the claims of the `UserInfo` endpoint.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` when the request fails.
    fn fetch_user_info(&self, access_token: &str) -> Result<PhpArray, Error>;

    /// `getClientAuthenticationMethod()`: the name of the client
    /// authentication method, from the registry of RFC 7591.
    fn get_client_authentication_method(&self) -> String;
}
