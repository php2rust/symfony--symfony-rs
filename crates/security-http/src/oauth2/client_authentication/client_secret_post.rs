//! Port of Symfony\Component\Security\Http\OAuth2\ClientAuthentication\ClientSecretPost.php:
//! sends the client secret in the body of the token request (RFC 6749,
//! Section 2.3.1).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/ClientAuthentication/ClientSecretPost.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_security_core::Error;

use super::{ClientAuthenticationInterface, check_secret};
use crate::oauth2::set_in;

/// `final class ClientSecretPost implements ClientAuthenticationInterface`.
#[derive(Clone)]
pub struct ClientSecretPost {
    client_secret: String,
}

impl std::fmt::Debug for ClientSecretPost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClientSecretPost").finish_non_exhaustive()
    }
}

impl ClientSecretPost {
    /// `new ClientSecretPost($clientSecret)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an empty secret.
    pub fn new(client_secret: impl Into<String>) -> Result<Self, Error> {
        let client_secret = client_secret.into();
        check_secret(&client_secret)?;

        Ok(Self { client_secret })
    }
}

impl ClientAuthenticationInterface for ClientSecretPost {
    fn authenticate(
        &self,
        _client_id: &str,
        _token_endpoint: &str,
        mut options: PhpArray,
    ) -> Result<PhpArray, Error> {
        set_in(
            &mut options,
            "body",
            "client_secret",
            Value::from(self.client_secret.as_str()),
        );

        Ok(options)
    }

    fn get_method(&self) -> &'static str {
        "client_secret_post"
    }
}
