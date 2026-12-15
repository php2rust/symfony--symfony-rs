//! Port of Symfony\Component\Security\Http\AccessToken\Oidc\OidcUserInfoTokenHandler.php:
//! the user of an access token, from the OIDC server's userinfo endpoint
//! (given or discovered).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/Oidc/OidcUserInfoTokenHandler.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use psr_log::{ContextValue, LoggerInterface};
use symfony_http_client::contracts::HttpClientInterface;
use symfony_security_core::Error;

use super::exception::missing_claim;
use super::oidc_token_handler::{
    DiscoveryCache, from_cache_error, invalid_credentials, to_cache_error,
};
use super::oidc_trait::{check_discovered_endpoint, create_user};
use crate::access_token::AccessTokenHandlerInterface;
use crate::access_token::cas::cas2_handler::client_error;
use crate::authenticator::fallback_user_loader::FallbackUserLoader;
use crate::authenticator::passport::badge::UserBadge;

/// `final class OidcUserInfoTokenHandler`.
pub struct OidcUserInfoTokenHandler {
    client: Arc<dyn HttpClientInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
    claim: String,
    discovery_cache: Option<Arc<dyn DiscoveryCache>>,
    oidc_configuration_cache_key: String,
}

impl OidcUserInfoTokenHandler {
    /// `new OidcUserInfoTokenHandler($client, $logger, $claim)`; PHP's
    /// `$claim` default is `'sub'`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        logger: Option<Arc<dyn LoggerInterface>>,
        claim: &str,
    ) -> Self {
        Self {
            client,
            logger,
            claim: claim.to_owned(),
            discovery_cache: None,
            oidc_configuration_cache_key: String::new(),
        }
    }

    /// `enableDiscovery($cache, $oidcConfigurationCacheKey)`.
    pub fn enable_discovery(
        &mut self,
        cache: Arc<dyn DiscoveryCache>,
        oidc_configuration_cache_key: &str,
    ) {
        self.discovery_cache = Some(cache);
        oidc_configuration_cache_key.clone_into(&mut self.oidc_configuration_cache_key);
    }

    /// The discovery callback: the configuration, saved only when the
    /// discovery URL is known (a cached configuration does not tell which
    /// URL served it).
    fn discover(&self, save: &mut bool) -> Result<Value, Error> {
        let mut options = PhpArray::new();
        options.insert("max_redirects", Value::Int(0));
        let response = self
            .client
            .request("GET", b".well-known/openid-configuration", options)
            .map_err(|e| client_error(&e))?;
        let config = response.to_array(true).map_err(|e| client_error(&e))?;
        let discovery_url = match response.get_info(Some("url")) {
            Value::String(url) => Some(url.to_string_lossy().into_owned()),
            _ => None,
        };
        check_discovered_endpoint(
            config.get(&Key::from("userinfo_endpoint")),
            "userinfo_endpoint",
            discovery_url.as_deref(),
        )?;
        // A cached configuration does not tell which URL served it, so
        // store only what has been checked against that URL
        *save = discovery_url.is_some_and(|url| !url.is_empty());

        Ok(Value::Array(config))
    }

    /// The discovered userinfo endpoint.
    fn user_info_endpoint(&self, cache: &dyn DiscoveryCache) -> Result<String, Error> {
        let key = self.oidc_configuration_cache_key.as_bytes();
        let mut discover = |_: &mut dyn super::oidc_token_handler::ExpiringItem,
                            save: &mut bool| {
            self.discover(save).map_err(to_cache_error)
        };
        let mut oidc_configuration = cache
            .get(key, &mut discover)
            .map_err(|e| from_cache_error(&e))?;
        if !matches!(oidc_configuration, Value::Array(_)) {
            // Raw JSON was cached before the discovered endpoints were
            // checked, refresh it to get it checked
            cache.delete(key).map_err(|e| from_cache_error(&e))?;
            oidc_configuration = cache
                .get(key, &mut discover)
                .map_err(|e| from_cache_error(&e))?;
        }

        // The endpoint was checked against the discovery URL before the
        // configuration was stored
        let endpoint = match &oidc_configuration {
            Value::Array(config) => config.get(&Key::from("userinfo_endpoint")),
            _ => None,
        };
        check_discovered_endpoint(endpoint, "userinfo_endpoint", None)
    }

    /// The second `try` block of `getUserBadgeFrom()`.
    fn badge(&self, access_token: &str, user_info_endpoint: &str) -> Result<UserBadge, Error> {
        let mut options = PhpArray::new();
        options.insert("auth_bearer", Value::from(access_token));
        options.insert("max_redirects", Value::Int(0));
        // Call the OIDC server to retrieve the user info
        // If the token is invalid or expired, the OIDC server will return
        // an error
        let claims = self
            .client
            .request("GET", user_info_endpoint.as_bytes(), options)
            .and_then(|response| response.to_array(true))
            .map_err(|e| client_error(&e))?;

        let identifier = claims
            .get(&Key::from(self.claim.as_str()))
            .filter(|value| value.is_truthy())
            .cloned()
            .ok_or_else(|| {
                missing_claim(&format!(
                    "\"{}\" claim not found on OIDC server response.",
                    self.claim
                ))
            })?;
        let identifier = php_value::ops::to_string(&identifier).map_err(Error::thrown)?;

        // UserLoader argument can be overridden by a UserProvider on
        // AccessTokenAuthenticator::authenticate
        let loader_claims = claims.clone();
        let claim = self.claim.clone();
        let loader = FallbackUserLoader::new(move |_: &str, _: Option<&PhpArray>| {
            let mut claims = loader_claims.clone();
            let identifier = claims
                .get(&Key::from(claim.as_str()))
                .cloned()
                .unwrap_or(Value::Null);
            claims.insert("user_identifier", identifier);
            create_user(&claims).map(|user| Some(user.into_ref()))
        });
        UserBadge::with_fallback_loader_and_attributes(
            &identifier.to_string_lossy(),
            loader,
            Some(claims),
        )
    }
}

impl AccessTokenHandlerInterface for OidcUserInfoTokenHandler {
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, Error> {
        let user_info_endpoint = if let Some(cache) = &self.discovery_cache {
            self.user_info_endpoint(cache.as_ref()).map_err(|e| {
                if let Some(logger) = &self.logger {
                    logger.error(
                        "An error occurred while requesting OIDC configuration.",
                        vec![
                            ("error".to_owned(), ContextValue::from(e.message.as_str())),
                            ("trace".to_owned(), ContextValue::from("")),
                        ],
                    );
                }
                invalid_credentials(e)
            })?
        } else {
            String::new()
        };

        self.badge(access_token, &user_info_endpoint).map_err(|e| {
            if e.is_a("TypeError") {
                return e;
            }
            if let Some(logger) = &self.logger {
                logger.error(
                    "An error occurred on OIDC server.",
                    vec![
                        ("error".to_owned(), ContextValue::from(e.message.as_str())),
                        ("trace".to_owned(), ContextValue::from("")),
                    ],
                );
            }
            invalid_credentials(e)
        })
    }
}
