//! Port of Symfony\Component\Security\Http\Authenticator\RemoteUserAuthenticator.php:
//! the user the web server authenticated, from `REMOTE_USER`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/RemoteUserAuthenticator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_log::LoggerInterface;
use symfony_http_foundation::request::Request;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::exception::Class;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::abstract_pre_authenticated_authenticator::{
    AbstractPreAuthenticatedAuthenticator, pre_authenticated_authenticator,
};

/// `RemoteUserAuthenticator::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\RemoteUserAuthenticator";

/// `final class RemoteUserAuthenticator extends
/// AbstractPreAuthenticatedAuthenticator`.
pub struct RemoteUserAuthenticator {
    parent: AbstractPreAuthenticatedAuthenticator,
    user_key: String,
}

impl RemoteUserAuthenticator {
    /// `new RemoteUserAuthenticator($userProvider, $tokenStorage,
    /// $firewallName, $userKey, $logger)`; the user key defaults to
    /// `REMOTE_USER`.
    pub fn new(
        user_provider: Arc<dyn UserProviderInterface>,
        token_storage: Arc<dyn TokenStorageInterface>,
        firewall_name: &str,
        user_key: Option<&str>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            parent: AbstractPreAuthenticatedAuthenticator::new(
                CLASS,
                user_provider,
                token_storage,
                firewall_name,
                logger,
            ),
            user_key: user_key.unwrap_or("REMOTE_USER").to_owned(),
        }
    }

    /// `extractUsername($request)`.
    ///
    /// # Errors
    ///
    /// `BadCredentialsException` without the user key, or for an empty one.
    pub fn extract_username(&self, request: &mut Request) -> Result<Option<String>, Error> {
        if !request.server().has(&self.user_key) {
            return Err(Error::new(
                Class::BadCredentials,
                format!("User key was not found: \"{}\".", self.user_key),
            ));
        }

        let value = request.server().get(&self.user_key, Value::Null);
        if value.identical(&Value::from("")) {
            return Err(Error::new(
                Class::BadCredentials,
                format!("User key is empty: \"{}\".", self.user_key),
            ));
        }

        Ok((!value.is_null())
            .then(|| value.to_php_string())
            .flatten()
            .map(|v| v.to_string_lossy().into_owned()))
    }
}

pre_authenticated_authenticator!(RemoteUserAuthenticator);
