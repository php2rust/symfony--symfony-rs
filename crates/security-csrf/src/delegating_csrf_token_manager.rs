//! Port of Symfony\Component\Security\Csrf\DelegatingCsrfTokenManager.php:
//! hands each token id over to the manager dedicated to it, if any.
//!
//! Token ids with no dedicated manager go to the decorated manager, so that
//! a token always comes from the manager that validates it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf DelegatingCsrfTokenManager.php

use std::fmt;
use std::sync::Arc;

use psr_container::ContainerInterface;

use crate::csrf_token::CsrfToken;
use crate::csrf_token_manager_interface::{CsrfTokenManagerInterface, CsrfTokenManagerRef};
use crate::exception::Error;
use crate::values::{CSRF_TOKEN_MANAGER_INTERFACE, token_manager_of};

/// `DelegatingCsrfTokenManager::class`.
pub const DELEGATING_CSRF_TOKEN_MANAGER: &str =
    "Symfony\\Component\\Security\\Csrf\\DelegatingCsrfTokenManager";

/// `final class DelegatingCsrfTokenManager implements
/// CsrfTokenManagerInterface`.
#[derive(Clone)]
pub struct DelegatingCsrfTokenManager {
    fallback_csrf_token_manager: CsrfTokenManagerRef,
    csrf_token_managers: Arc<dyn ContainerInterface>,
}

impl fmt::Debug for DelegatingCsrfTokenManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DelegatingCsrfTokenManager")
            .field(
                "fallback_csrf_token_manager",
                &self.fallback_csrf_token_manager,
            )
            .finish_non_exhaustive()
    }
}

impl DelegatingCsrfTokenManager {
    /// `new DelegatingCsrfTokenManager($fallbackCsrfTokenManager,
    /// $csrfTokenManagers)`: the locator gives the managers
    /// ([`token_manager_value`](crate::values::token_manager_value)) by
    /// token id.
    pub fn new(
        fallback_csrf_token_manager: CsrfTokenManagerRef,
        csrf_token_managers: Arc<dyn ContainerInterface>,
    ) -> Self {
        Self {
            fallback_csrf_token_manager,
            csrf_token_managers,
        }
    }

    /// `getCsrfTokenManager($tokenId)`.
    fn manager(&self, token_id: &str) -> Result<CsrfTokenManagerRef, Error> {
        if !self.csrf_token_managers.has(token_id.as_bytes()) {
            return Ok(Arc::clone(&self.fallback_csrf_token_manager));
        }
        // a PSR-11 error carries no class name: it is reported under the
        // interface every such error implements
        let manager = self
            .csrf_token_managers
            .get(token_id.as_bytes())
            .map_err(|error| {
                Error::Php(
                    psr_container::CONTAINER_EXCEPTION_INTERFACE,
                    error.to_string(),
                )
            })?;
        token_manager_of(&manager).ok_or_else(|| {
            Error::Php(
                "TypeError",
                format!(
                    "{DELEGATING_CSRF_TOKEN_MANAGER}::getCsrfTokenManager(): Return value must be of type {CSRF_TOKEN_MANAGER_INTERFACE}, {} returned",
                    manager.debug_type()
                ),
            )
        })
    }
}

impl CsrfTokenManagerInterface for DelegatingCsrfTokenManager {
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, Error> {
        self.manager(token_id)?.get_token(token_id)
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, Error> {
        self.manager(token_id)?.refresh_token(token_id)
    }

    fn remove_token(&self, token_id: &str) -> Result<Option<String>, Error> {
        self.manager(token_id)?.remove_token(token_id)
    }

    fn is_token_valid(&self, token: &CsrfToken) -> Result<bool, Error> {
        self.manager(token.get_id())?.is_token_valid(token)
    }

    fn class(&self) -> &'static str {
        DELEGATING_CSRF_TOKEN_MANAGER
    }
}
