//! Port of Symfony\Component\Security\Http\OAuth2\ClientAuthentication\ClientSecretBasic.php:
//! sends the client identifier and secret as HTTP Basic credentials (RFC
//! 6749, Section 2.3.1).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/ClientAuthentication/ClientSecretBasic.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_security_core::Error;

use super::{ClientAuthenticationInterface, check_secret};

/// `final class ClientSecretBasic implements ClientAuthenticationInterface`.
#[derive(Clone)]
pub struct ClientSecretBasic {
    client_secret: String,
}

impl std::fmt::Debug for ClientSecretBasic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClientSecretBasic").finish_non_exhaustive()
    }
}

impl ClientSecretBasic {
    /// `new ClientSecretBasic($clientSecret)`.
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

impl ClientAuthenticationInterface for ClientSecretBasic {
    fn authenticate(
        &self,
        client_id: &str,
        _token_endpoint: &str,
        mut options: PhpArray,
    ) -> Result<PhpArray, Error> {
        // each form-urlencoded, so that a colon, a percent sign or a non-ASCII
        // byte in either of them survives
        let mut credentials =
            php2rs_compatibility_tools::value::url::urlencode(client_id.as_bytes());
        credentials.push(b':');
        credentials.extend(php2rs_compatibility_tools::value::url::urlencode(
            self.client_secret.as_bytes(),
        ));
        options.insert("auth_basic", Value::string(credentials));

        Ok(options)
    }

    fn get_method(&self) -> &'static str {
        "client_secret_basic"
    }
}
