//! Port of Symfony\Bundle\SecurityBundle\Controller\OidcLoginStartController.php:
//! starts the
//! OIDC Authorization Code Flow of an `oidc_login` firewall by a redirect to the
//! provider.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Controller/OidcLoginStartController.php

use std::sync::Arc;

use psr_container::ContainerInterface;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;

use super::{boxed, not_found};
use crate::services::authenticators::entry_point_of;

/// `OidcLoginStartController::class`.
pub const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Controller\\OidcLoginStartController";

/// `final class OidcLoginStartController`.
#[derive(Clone)]
pub struct OidcLoginStartController {
    authenticators: Arc<dyn ContainerInterface>,
}

impl std::fmt::Debug for OidcLoginStartController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OidcLoginStartController")
            .finish_non_exhaustive()
    }
}

impl OidcLoginStartController {
    /// `new OidcLoginStartController($authenticators)`: the `oidc_login`
    /// authenticators, by firewall name.
    pub fn new(authenticators: Arc<dyn ContainerInterface>) -> Self {
        Self { authenticators }
    }

    /// `__invoke($request, $firewallName)`.
    ///
    /// # Errors
    ///
    /// A 404 exception when the firewall has no such authenticator; what the
    /// container or the authenticator throws.
    pub fn invoke(
        &self,
        request: &RequestHandle,
        firewall_name: &str,
    ) -> Result<Response, Throwable> {
        if !self.authenticators.has(firewall_name.as_bytes()) {
            return Err(not_found(format!(
                "No \"oidc_login\" authenticator is registered for the \"{firewall_name}\" firewall."
            )));
        }

        let value = self
            .authenticators
            .get(firewall_name.as_bytes())
            .map_err(|e| boxed(Error::php("RuntimeException", e.to_string())))?;
        let entry_point = entry_point_of(&value).ok_or_else(|| {
            boxed(Error::php(
                "Error",
                format!("Call to undefined method {}::start()", value.debug_type()),
            ))
        })?;
        entry_point.start(request, None)
    }
}
