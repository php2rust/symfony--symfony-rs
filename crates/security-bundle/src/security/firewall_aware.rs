//! Port of Symfony\Bundle\SecurityBundle\Security\FirewallAwareTrait.php:
//! the service of the current request's firewall, from a locator of
//! services by firewall name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Security/FirewallAwareTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_container::ContainerInterface;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;

use super::firewall_map::FirewallMap;

/// `trait FirewallAwareTrait`: what a class that uses it holds.
pub struct FirewallAware {
    locator: Arc<dyn ContainerInterface>,
    request_stack: RequestStack,
    firewall_map: Arc<FirewallMap>,
    /// `str_replace('FirewallAware', '', static::class)`.
    service_identifier: &'static str,
    /// `static::FIREWALL_OPTION`, when the class defines it.
    firewall_option: Option<&'static str>,
}

impl FirewallAware {
    /// The state of a class of `service_identifier` (its class name
    /// without `FirewallAware`) that uses the trait, with its
    /// `FIREWALL_OPTION` constant if any.
    pub fn new(
        firewall_map: Arc<FirewallMap>,
        locator: Arc<dyn ContainerInterface>,
        request_stack: RequestStack,
        service_identifier: &'static str,
        firewall_option: Option<&'static str>,
    ) -> Self {
        Self {
            locator,
            request_stack,
            firewall_map,
            service_identifier,
            firewall_option,
        }
    }

    /// `getForFirewall()`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` without a request, a firewall or a service for
    /// the firewall; what the firewall map or the locator throws.
    pub fn get_for_firewall(&self) -> Result<Value, Throwable> {
        let service_identifier = self.service_identifier;
        let Some(request) = self.request_stack.get_current_request() else {
            return Err(logic(format!(
                "Cannot determine the correct {service_identifier} to use: there is no active Request and so, the firewall cannot be determined. Try using a specific {service_identifier} service."
            )));
        };

        let Some(firewall) = self.firewall_map.get_firewall_config(&request)? else {
            return Err(logic(format!(
                "No {service_identifier} found as the current route is not covered by a firewall."
            )));
        };

        let firewall_name = firewall.get_name();
        if !self.locator.has(firewall_name.as_bytes()) {
            let message = match self.firewall_option {
                None => format!("No {service_identifier} found for this firewall."),
                Some(option) => format!(
                    "No {service_identifier} found for this firewall. Did you forget to add a \"{option}\" key under your \"{firewall_name}\" firewall?"
                ),
            };

            return Err(logic(message));
        }

        self.locator.get(firewall_name.as_bytes())
    }
}

fn logic(message: String) -> Throwable {
    Arc::new(Error::php("LogicException", message))
}
