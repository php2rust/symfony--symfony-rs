//! Port of Symfony\Component\Security\Http\Firewall\OidcTokenRefreshListener.php:
//! renews the `OpenID` Connect access token of the logged-in user before it
//! expires.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/OidcTokenRefreshListener.php

use std::sync::Arc;

use psr_log::{ContextValue, LoggerInterface};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;

use super::context_listener::CONTEXT_LISTENER;
use crate::attribute::FirewallListenerOrder;
use crate::authenticator::oidc::OidcTokenRefresher;
use crate::exception::OIDC_INVALID_GRANT_EXCEPTION;
use crate::firewall::firewall_listener_interface::FirewallListenerInterface;

/// `OidcTokenRefreshListener::class`.
pub const OIDC_TOKEN_REFRESH_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\OidcTokenRefreshListener";

/// `final class OidcTokenRefreshListener extends AbstractListener`.
pub struct OidcTokenRefreshListener {
    token_storage: Arc<dyn TokenStorageInterface>,
    refresher: Arc<OidcTokenRefresher>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

fn context(e: Error) -> Vec<(String, ContextValue)> {
    vec![("exception".to_owned(), ContextValue::Exception(Arc::new(e)))]
}

impl OidcTokenRefreshListener {
    /// `new OidcTokenRefreshListener($tokenStorage, $refresher, $logger)`.
    pub fn new(
        token_storage: Arc<dyn TokenStorageInterface>,
        refresher: Arc<OidcTokenRefresher>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            token_storage,
            refresher,
            logger,
        }
    }
}

impl FirewallListenerInterface for OidcTokenRefreshListener {
    fn class(&self) -> &'static str {
        OIDC_TOKEN_REFRESH_LISTENER
    }

    /// Always defers to `authenticate()`: a lazy firewall calls `supports()`
    /// on every listener before the security token is restored.
    fn supports(&self, _request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(None)
    }

    fn authenticate(&self, _event: &mut RequestEvent) -> Result<(), Throwable> {
        let Some(token) = self.token_storage.get_token().map_err(security)? else {
            return Ok(());
        };

        match self.refresher.refresh_if_needed(&token) {
            Ok(renewed) => {
                if let Some(logger) = self.logger.as_ref().filter(|_| renewed) {
                    logger.debug(
                        "Renewed the OIDC access token of the logged-in user.",
                        Vec::new(),
                    );
                }

                Ok(())
            }
            Err(e) if e.class.name() == OIDC_INVALID_GRANT_EXCEPTION => {
                if let Some(logger) = &self.logger {
                    logger.info(
                        "The OIDC provider no longer honors the refresh token; logging the user out.",
                        context(e),
                    );
                }

                self.token_storage.set_token(None).map_err(security)
            }
            Err(e) if e.is_authentication_exception() => {
                // the renewal is tried again on the next request, with the
                // tokens left untouched
                if let Some(logger) = &self.logger {
                    logger.warning(
                        "Could not renew the OIDC access token of the logged-in user.",
                        context(e),
                    );
                }

                Ok(())
            }
            Err(e) => Err(security(e)),
        }
    }

    fn order(&self) -> FirewallListenerOrder {
        FirewallListenerOrder::after([CONTEXT_LISTENER])
    }
}
