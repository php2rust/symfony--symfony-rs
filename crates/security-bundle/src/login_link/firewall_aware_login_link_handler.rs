//! Port of Symfony\Bundle\SecurityBundle\LoginLink\FirewallAwareLoginLinkHandler.php:
//! decorates the login link handler of the current firewall.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle LoginLink/FirewallAwareLoginLinkHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_container::ContainerInterface;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::user::UserRef;
use symfony_security_http::login_link::{LoginLinkDetails, LoginLinkHandlerInterface};

use crate::security::FirewallMap;
use crate::security::firewall_aware::FirewallAware;
use crate::services::lazy_handlers;
use crate::services::object::ServiceObject;

/// `FirewallAwareLoginLinkHandler::FIREWALL_OPTION`.
const FIREWALL_OPTION: &str = "login_link";

/// `str_replace('FirewallAware', '', static::class)`.
const SERVICE_IDENTIFIER: &str = "Symfony\\Bundle\\SecurityBundle\\LoginLink\\LoginLinkHandler";

/// `class FirewallAwareLoginLinkHandler implements
/// LoginLinkHandlerInterface`.
pub struct FirewallAwareLoginLinkHandler(FirewallAware);

impl FirewallAwareLoginLinkHandler {
    /// `new FirewallAwareLoginLinkHandler($firewallMap,
    /// $loginLinkHandlerLocator, $requestStack)`.
    pub fn new(
        firewall_map: Arc<FirewallMap>,
        login_link_handler_locator: Arc<dyn ContainerInterface>,
        request_stack: RequestStack,
    ) -> Self {
        Self(FirewallAware::new(
            firewall_map,
            login_link_handler_locator,
            request_stack,
            SERVICE_IDENTIFIER,
            Some(FIREWALL_OPTION),
        ))
    }

    /// `$this->getForFirewall()`, as the login link handler it is.
    fn handler(&self) -> Result<Arc<dyn LoginLinkHandlerInterface>, Error> {
        let service = self.0.get_for_firewall().map_err(|e| error(&e))?;
        login_link_handler_of(&service).ok_or_else(|| {
            Error::php(
                "Error",
                "The firewall's login link handler is not a Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkHandlerInterface.",
            )
        })
    }
}

/// The login link handler a value holds.
pub fn login_link_handler_of(value: &Value) -> Option<Arc<dyn LoginLinkHandlerInterface>> {
    lazy_handlers::login_link_handler(value, ServiceObject::<dyn LoginLinkHandlerInterface>::of)
}

/// What the firewall map or the locator threw, as a security error.
fn error(e: &Throwable) -> Error {
    e.downcast_ref::<Error>().cloned().unwrap_or_else(|| {
        let class = symfony_http_kernel::exception::class_of(&**e);
        Error::php(class, e.to_string())
    })
}

impl LoginLinkHandlerInterface for FirewallAwareLoginLinkHandler {
    fn create_login_link(
        &self,
        user: &UserRef,
        request: Option<&RequestHandle>,
        lifetime: Option<i64>,
        parameters: &PhpArray,
    ) -> Result<LoginLinkDetails, Error> {
        self.handler()?
            .create_login_link(user, request, lifetime, parameters)
    }

    fn consume_login_link(&self, request: &RequestHandle) -> Result<UserRef, Error> {
        self.handler()?.consume_login_link(request)
    }
}
