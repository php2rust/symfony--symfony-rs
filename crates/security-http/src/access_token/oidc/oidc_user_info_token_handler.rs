//! Port of Symfony\Component\Security\Http\AccessToken\Oidc\OidcUserInfoTokenHandler.php:
//! the user of an access token, from the OIDC server's userinfo endpoint
//! (given or discovered).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/Oidc/OidcUserInfoTokenHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_log::{ContextValue, LoggerInterface};
use symfony_http_client::contracts::HttpClientInterface;
use symfony_security_core::Error;

use super::exception::missing_claim;
use super::oidc_token_handler::{DiscoveryCache, invalid_credentials};
use super::oidc_trait::{check_discovered_endpoint, create_user};
use crate::access_token::AccessTokenHandlerInterface;
use crate::access_token::cas::cas2_handler::client_error;
use crate::authenticator::fallback_user_loader::FallbackUserLoader;
use crate::authenticator::passport::badge::UserBadge;
use crate::oidc::{OidcDiscovery, OidcDiscoveryOptions};

/// `final class OidcUserInfoTokenHandler`.
pub struct OidcUserInfoTokenHandler {
    client: Arc<dyn HttpClientInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
    claim: String,
    discovery: Option<OidcDiscovery>,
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
            discovery: None,
        }
    }

    /// `enableDiscovery($cache, $oidcConfigurationCacheKey)`.
    pub fn enable_discovery(
        &mut self,
        cache: Arc<dyn DiscoveryCache>,
        oidc_configuration_cache_key: &str,
    ) {
        // no TTL: the cache pool decides, as it did before this delegated to
        // OidcDiscovery; ".document" keeps the key clear of the entries that
        // previous releases wrote under the bare one
        self.discovery = Some(OidcDiscovery::new(
            Arc::clone(&self.client),
            cache,
            OidcDiscoveryOptions {
                cache_ttl: None,
                cache_key: Some(format!("{oidc_configuration_cache_key}.document")),
                checked_endpoints: vec!["userinfo_endpoint".to_owned()],
                ..OidcDiscoveryOptions::default()
            },
        ));
    }

    /// `reset()`.
    pub fn reset(&self) {
        if let Some(discovery) = &self.discovery {
            discovery.reset();
        }
    }

    /// The discovered userinfo endpoint. Its scheme was checked against the
    /// URL that served the document before the configuration was cached.
    fn user_info_endpoint(discovery: &OidcDiscovery) -> Result<String, Error> {
        check_discovered_endpoint(
            discovery
                .get_configuration()?
                .get(&Key::from("userinfo_endpoint")),
            "userinfo_endpoint",
            None,
        )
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
        let identifier = php2rs_compatibility_tools::value::ops::to_string(&identifier)
            .map_err(Error::thrown)?;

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
        let user_info_endpoint = if let Some(discovery) = &self.discovery {
            Self::user_info_endpoint(discovery).map_err(|e| {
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
