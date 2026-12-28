//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\RegisterEntryPointPass.php:
//! picks each firewall's entry point among its authenticators.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/RegisterEntryPointPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::{pass, string_list};
use crate::dependency_injection::security_extension::{invalid_configuration, ref_value, string};

/// `AuthenticationEntryPointInterface::class`.
const AUTHENTICATION_ENTRY_POINT_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\EntryPoint\\AuthenticationEntryPointInterface";
/// `FallbackAuthenticationEntryPointInterface::class`.
const FALLBACK_AUTHENTICATION_ENTRY_POINT_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\EntryPoint\\FallbackAuthenticationEntryPointInterface";

pass!(
    /// `class RegisterEntryPointPass implements CompilerPassInterface`.
    RegisterEntryPointPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\RegisterEntryPointPass"
);

impl CompilerPassInterface for RegisterEntryPointPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_parameter("security.firewalls") {
            return Ok(());
        }

        for firewall_name in string_list(container, "security.firewalls")? {
            let indexed = format!("security.{firewall_name}._indexed_authenticators");
            if !container.has_definition(&format!("security.authenticator.manager.{firewall_name}"))
                || !container.has_parameter(&indexed)
            {
                continue;
            }

            let mut entry_points = PhpArray::new();
            let mut fallback_entry_points = PhpArray::new();
            let indexed_authenticators = container.get_parameter(&indexed)?;
            // this is a compile-only parameter, removing it cleans up space and avoids unintended usage
            container.get_parameter_bag_mut().remove(&indexed)?;
            let indexed_authenticators = indexed_authenticators
                .as_array()
                .cloned()
                .unwrap_or_default();
            for (key, authenticator_id) in &indexed_authenticators {
                let authenticator_id = string(authenticator_id);
                if !container.has(&authenticator_id) {
                    continue;
                }

                // because this pass runs before ResolveChildDefinitionPass, child definitions didn't inherit the parent class yet
                let mut definition = container.find_definition(&authenticator_id)?;
                let authenticator_class = loop {
                    match (definition.class(), definition.parent()) {
                        (Some(class), _) if !class.is_empty() => break Some(class),
                        (_, Some(parent)) => definition = container.find_definition(&parent)?,
                        _ => break None,
                    }
                };

                let registry = container.class_registry();
                let is_a = |interface: &str| {
                    authenticator_class
                        .as_deref()
                        .is_some_and(|class| registry.is_a(class, interface))
                };
                if is_a(FALLBACK_AUTHENTICATION_ENTRY_POINT_INTERFACE) {
                    fallback_entry_points
                        .insert(key.clone(), Value::from(authenticator_id.as_str()));
                } else if is_a(AUTHENTICATION_ENTRY_POINT_INTERFACE) {
                    entry_points.insert(key.clone(), Value::from(authenticator_id.as_str()));
                }
            }

            if entry_points.is_empty() && fallback_entry_points.is_empty() {
                continue;
            }

            let config = container
                .get_definition(&format!("security.firewall.map.config.{firewall_name}"))?;
            let configured_entry_point = config.argument(7)?;

            let entry_point = if configured_entry_point.is_null() {
                // a fallback entry point only stands in for a firewall that declares no other
                // one, so that an authenticator gaining one never makes a firewall ambiguous
                if entry_points.is_empty() {
                    entry_points = fallback_entry_points;
                }
                if entry_points.len() == 1 {
                    entry_points.values().next().cloned().unwrap_or_default()
                } else {
                    let names: Vec<String> = entry_points
                        .iter()
                        .map(|(key, service_id)| match key {
                            Key::Int(_) => string(service_id),
                            Key::Str(s) if is_numeric(s.as_bytes()) => string(service_id),
                            Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
                        })
                        .collect();
                    return Err(invalid_configuration(format!(
                        "Because you have multiple authenticators in firewall \"{firewall_name}\", you need to set the \"entry_point\" key to one of your authenticators (\"{}\") or a service ID implementing \"{AUTHENTICATION_ENTRY_POINT_INTERFACE}\". The \"entry_point\" determines what should happen (e.g. redirect to \"/login\") when an anonymous user tries to access a protected page.",
                        names.join("\", \"")
                    )));
                }
            } else {
                // allow entry points to be configured by authenticator key (e.g. "http_basic")
                let key = Key::from(string(&configured_entry_point).as_str());
                entry_points
                    .get(&key)
                    .or_else(|| fallback_entry_points.get(&key))
                    .cloned()
                    .unwrap_or(configured_entry_point)
            };

            config.replace_argument(7, entry_point.clone())?;
            container
                .get_definition(&format!("security.exception_listener.{firewall_name}"))?
                .replace_argument(4, ref_value(&string(&entry_point)))?;
        }
        Ok(())
    }
}

/// `is_numeric()` of a string key (array keys that look like integers
/// are already integers, so this is about the others, such as "1.5").
fn is_numeric(s: &[u8]) -> bool {
    std::str::from_utf8(s)
        .ok()
        .map(str::trim)
        .is_some_and(|t| !t.is_empty() && t.parse::<f64>().is_ok())
}
