//! Port of Symfony\Bundle\SecurityBundle\RememberMe\FirewallAwareRememberMeHandler.php:
//! decorates the remember-me handler of the current firewall.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle RememberMe/FirewallAwareRememberMeHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_container::ContainerInterface;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::user::UserRef;
use symfony_security_http::remember_me::{RememberMeDetails, RememberMeHandlerInterface};

use crate::security::FirewallMap;
use crate::security::firewall_aware::FirewallAware;
use crate::services::lazy_handlers;
use crate::services::object::ServiceObject;

/// `FirewallAwareRememberMeHandler::FIREWALL_OPTION`.
const FIREWALL_OPTION: &str = "remember_me";

/// `str_replace('FirewallAware', '', static::class)`.
const SERVICE_IDENTIFIER: &str = "Symfony\\Bundle\\SecurityBundle\\RememberMe\\RememberMeHandler";

/// `final class FirewallAwareRememberMeHandler implements
/// RememberMeHandlerInterface`.
pub struct FirewallAwareRememberMeHandler(FirewallAware);

impl FirewallAwareRememberMeHandler {
    /// `FirewallAwareRememberMeHandler::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\SecurityBundle\\RememberMe\\FirewallAwareRememberMeHandler";

    /// `new FirewallAwareRememberMeHandler($firewallMap,
    /// $rememberMeHandlerLocator, $requestStack)`.
    pub fn new(
        firewall_map: Arc<FirewallMap>,
        remember_me_handler_locator: Arc<dyn ContainerInterface>,
        request_stack: RequestStack,
    ) -> Self {
        Self(FirewallAware::new(
            firewall_map,
            remember_me_handler_locator,
            request_stack,
            SERVICE_IDENTIFIER,
            Some(FIREWALL_OPTION),
        ))
    }

    /// `$this->getForFirewall()`, as the remember-me handler it is.
    fn handler(&self) -> Result<Arc<dyn RememberMeHandlerInterface>, Error> {
        let service = self.0.get_for_firewall().map_err(|e| error(&e))?;
        remember_me_handler_of(&service).ok_or_else(|| {
            Error::php(
                "Error",
                "The firewall's remember-me handler is not a Symfony\\Component\\Security\\Http\\RememberMe\\RememberMeHandlerInterface.",
            )
        })
    }
}

/// The remember-me handler a value holds.
pub fn remember_me_handler_of(value: &Value) -> Option<Arc<dyn RememberMeHandlerInterface>> {
    lazy_handlers::remember_me_handler(value, ServiceObject::<dyn RememberMeHandlerInterface>::of)
}

/// What the firewall map or the locator threw, as a security error.
fn error(e: &Throwable) -> Error {
    e.downcast_ref::<Error>().cloned().unwrap_or_else(|| {
        let class = symfony_http_kernel::exception::class_of(&**e);
        Error::php(class, e.to_string())
    })
}

impl RememberMeHandlerInterface for FirewallAwareRememberMeHandler {
    fn create_remember_me_cookie(&self, user: &UserRef) -> Result<(), Error> {
        self.handler()?.create_remember_me_cookie(user)
    }

    fn consume_remember_me_cookie(
        &self,
        remember_me_details: &RememberMeDetails,
    ) -> Result<UserRef, Error> {
        self.handler()?
            .consume_remember_me_cookie(remember_me_details)
    }

    fn clear_remember_me_cookie(&self) -> Result<(), Error> {
        self.handler()?.clear_remember_me_cookie()
    }
}
