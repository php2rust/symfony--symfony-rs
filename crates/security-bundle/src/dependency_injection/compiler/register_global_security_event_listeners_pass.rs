//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\RegisterGlobalSecurityEventListenersPass.php:
//! copies the global listeners of the security events to each
//! firewall's event dispatcher.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/RegisterGlobalSecurityEventListenersPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::{pass, string_list};
use crate::dependency_injection::security_extension::string;

/// `EVENT_BUBBLING_EVENTS`.
const EVENT_BUBBLING_EVENTS: [&str; 13] = [
    "Symfony\\Component\\Security\\Http\\Event\\CheckPassportEvent",
    "Symfony\\Component\\Security\\Http\\Event\\LoginFailureEvent",
    "Symfony\\Component\\Security\\Http\\Event\\LoginSuccessEvent",
    "Symfony\\Component\\Security\\Http\\Event\\LogoutEvent",
    "Symfony\\Component\\Security\\Http\\Event\\AuthenticationTokenCreatedEvent",
    "Symfony\\Component\\Security\\Core\\Event\\AuthenticationSuccessEvent",
    "Symfony\\Component\\Security\\Http\\Event\\InteractiveLoginEvent",
    "Symfony\\Component\\Security\\Http\\Event\\CheckRefreshedUserEvent",
    "Symfony\\Component\\Security\\Http\\Event\\TokenDeauthenticatedEvent",
    "Symfony\\Component\\Security\\Http\\Event\\OidcAuthorizationRequestEvent",
    "Symfony\\Component\\RateLimiter\\Event\\RateLimitExceededEvent",
    // When events are registered by their name
    // AuthenticationEvents::AUTHENTICATION_SUCCESS
    "security.authentication.success",
    // SecurityEvents::INTERACTIVE_LOGIN
    "security.interactive_login",
];

pass!(
    /// `class RegisterGlobalSecurityEventListenersPass implements CompilerPassInterface`.
    RegisterGlobalSecurityEventListenersPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\RegisterGlobalSecurityEventListenersPass"
);

impl CompilerPassInterface for RegisterGlobalSecurityEventListenersPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has("event_dispatcher") || !container.has_parameter("security.firewalls") {
            return Ok(());
        }

        let mut firewall_dispatchers = Vec::new();
        for firewall_name in string_list(container, "security.firewalls")? {
            let id = format!("security.event_dispatcher.{firewall_name}");
            if !container.has(&id) {
                continue;
            }
            firewall_dispatchers.push(container.find_definition(&id)?);
        }

        let global_dispatcher = container.find_definition("event_dispatcher")?;
        for method_call in global_dispatcher.method_calls().values() {
            let Some(method_call) = method_call.as_array() else {
                continue;
            };
            if string(method_call.get(&Key::Int(0)).unwrap_or(&Value::Null)) != "addListener" {
                continue;
            }

            let arguments = method_call
                .get(&Key::Int(1))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_else(PhpArray::new);
            // in_array(..., true): only a string event name can match.
            let is_bubbling = matches!(
                arguments.get(&Key::Int(0)),
                Some(Value::String(name)) if EVENT_BUBBLING_EVENTS.iter().any(|e| e.as_bytes() == name.as_bytes())
            );
            if !is_bubbling {
                continue;
            }

            for firewall_dispatcher in &firewall_dispatchers {
                firewall_dispatcher.add_method_call("addListener", arguments.clone(), false)?;
            }
        }
        Ok(())
    }
}
