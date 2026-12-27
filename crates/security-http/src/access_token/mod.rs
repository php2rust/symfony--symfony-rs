//! Port of Symfony\Component\Security\Http\AccessToken\AccessTokenExtractorInterface.php
//! and AccessTokenHandlerInterface.php: where an access token comes from,
//! and the user it is for.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/AccessTokenExtractorInterface.php AccessToken/AccessTokenHandlerInterface.php

/// `AccessToken\Cas`.
#[cfg(feature = "http-client")]
pub mod cas {
    pub mod cas2_handler;

    pub use cas2_handler::Cas2Handler;
}
pub mod chain_access_token_extractor;
/// `AccessToken\Dpop`.
#[cfg(feature = "oidc")]
pub mod dpop;
pub mod form_encoded_body_extractor;
pub mod header_access_token_extractor;
/// `AccessToken\Oidc`.
#[cfg(feature = "oidc")]
pub mod oidc {
    pub mod exception;
    pub mod jose;
    pub mod jwe;
    pub mod oidc_token_generator;
    pub mod oidc_token_handler;
    mod oidc_trait;
    pub mod oidc_user_info_token_handler;

    pub use oidc_token_generator::OidcTokenGenerator;
    pub use oidc_token_handler::{OidcTokenHandler, OidcTokenHandlerOptions};
    pub use oidc_user_info_token_handler::OidcUserInfoTokenHandler;
}
/// `AccessToken\OAuth2`.
#[cfg(feature = "oidc")]
pub mod oauth2 {
    pub mod oauth2_token_handler;

    pub use oauth2_token_handler::{Oauth2TokenHandler, Oauth2TokenHandlerOptions};
}
pub mod query_access_token_extractor;
pub mod sender_constraint_interface;

pub use chain_access_token_extractor::ChainAccessTokenExtractor;
pub use form_encoded_body_extractor::FormEncodedBodyExtractor;
pub use header_access_token_extractor::HeaderAccessTokenExtractor;
pub use query_access_token_extractor::QueryAccessTokenExtractor;
pub use sender_constraint_interface::{Challenge, SenderConstraintInterface};
use symfony_http_foundation::request::Request;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;

use crate::authenticator::passport::badge::UserBadge;

/// `interface AccessTokenExtractorInterface`.
pub trait AccessTokenExtractorInterface: Send + Sync {
    /// `get_debug_type($extractor)`.
    fn class(&self) -> &str;

    /// `extractAccessToken($request)`.
    ///
    /// # Errors
    ///
    /// What reading the request throws.
    fn extract_access_token(&self, request: &mut Request) -> Result<Option<String>, Throwable>;
}

/// `interface AccessTokenHandlerInterface`.
pub trait AccessTokenHandlerInterface: Send + Sync {
    /// `getUserBadgeFrom($accessToken)`.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` when the token is not valid.
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, Error>;
}
