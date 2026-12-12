//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\SortFirewallListenersPass.php:
//! sorts each firewall's listeners by their `getPriority()`.
//!
//! The priority comes from the class registry: the static method's
//! implementation, or its recorded return value.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/SortFirewallListenersPass.php

use std::collections::HashMap;

use php_value::{PhpArray, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Reference, Result};

use super::{pass, string_list};
use crate::dependency_injection::security_extension::string;

/// `FirewallListenerInterface::class`.
const FIREWALL_LISTENER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\FirewallListenerInterface";

pass!(
    /// `class SortFirewallListenersPass implements CompilerPassInterface`.
    SortFirewallListenersPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\SortFirewallListenersPass"
);

impl CompilerPassInterface for SortFirewallListenersPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_parameter("security.firewalls") {
            return Ok(());
        }

        for firewall_name in string_list(container, "security.firewalls")? {
            let firewall_context_definition = container
                .get_definition(&format!("security.firewall.map.context.{firewall_name}"))?;
            sort_firewall_context_listeners(&firewall_context_definition, container)?;
        }
        Ok(())
    }
}

/// The service id of a listener reference.
fn reference_id(value: &Value) -> String {
    Reference::from_value(value).map_or_else(|| string(value), |r| r.id().to_owned())
}

/// `sortFirewallContextListeners()`.
fn sort_firewall_context_listeners(
    definition: &Definition,
    container: &mut ContainerBuilder,
) -> Result<()> {
    let argument = definition.argument(0)?;
    let Some(listener_iterator_argument) = IteratorArgument::from_value(&argument) else {
        return Err(Error::invalid_argument(
            "The first argument of a firewall context must be an IteratorArgument.",
        ));
    };
    let priorities_by_service_id = get_listener_priorities(&listener_iterator_argument, container)?;

    let mut listeners: Vec<Value> = listener_iterator_argument
        .values()
        .values()
        .cloned()
        .collect();
    // usort() is stable since PHP 8.0.
    listeners.sort_by(|a, b| {
        let a = priorities_by_service_id
            .get(&reference_id(a))
            .copied()
            .unwrap_or(0);
        let b = priorities_by_service_id
            .get(&reference_id(b))
            .copied()
            .unwrap_or(0);
        b.cmp(&a)
    });

    listener_iterator_argument.set_values(PhpArray::list(listeners));
    Ok(())
}

/// `getListenerPriorities()`.
fn get_listener_priorities(
    listeners: &IteratorArgument,
    container: &mut ContainerBuilder,
) -> Result<HashMap<String, i64>> {
    let mut priorities = HashMap::new();

    for reference in listeners.values().values() {
        let id = reference_id(reference);
        let def = container.get_definition(&id)?;

        // We must assume that the class value has been correctly filled, even if the service is created by a factory
        let class = def.class();

        let Some(r) = container.get_reflection_class(class.as_deref(), true)? else {
            return Err(Error::invalid_argument(format!(
                "Class \"{}\" used for service \"{id}\" cannot be found.",
                class.unwrap_or_default()
            )));
        };

        let mut priority = 0;
        let registry = container.class_registry();
        if r.name != FIREWALL_LISTENER_INTERFACE
            && registry.is_a(&r.name, FIREWALL_LISTENER_INTERFACE)
        {
            priority = get_priority(container, &r.name)?;
        }

        priorities.insert(id, priority);
    }

    Ok(priorities)
}

/// `$r->getMethod('getPriority')->invoke(null)`.
fn get_priority(container: &ContainerBuilder, class: &str) -> Result<i64> {
    let registry = container.class_registry();
    let method = registry.class(class).and_then(|metadata| {
        registry
            .find_method(&metadata, "getPriority")
            .map(|(_, m)| m)
    });
    let Some(method) = method else {
        return Err(Error::new(
            symfony_dependency_injection::ErrorKind::Other("ReflectionException".to_owned()),
            format!("Method {class}::getPriority() does not exist"),
        ));
    };
    let value = match (method.implementation, method.returns) {
        (Some(implementation), _) => implementation.call(&PhpArray::new())?,
        (None, Some(returns)) => returns,
        (None, None) => {
            return Err(Error::logic(format!(
                "Calling \"{class}::getPriority()\" needs PHP code to run, which this build-time port does not do; the class metadata must give its return value."
            )));
        }
    };
    Ok(php_value::ops::to_int(&value))
}
