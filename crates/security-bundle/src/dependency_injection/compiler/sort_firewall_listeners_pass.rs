//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\SortFirewallListenersPass.php:
//! sorts each firewall's listeners by their `getPriority()`.
//!
//! The priority comes from the class registry: the static method's
//! implementation, or its recorded return value.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/SortFirewallListenersPass.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::bundle_support::attribute_argument;
use symfony_dependency_injection::class_metadata::ClassMetadata;
use symfony_dependency_injection::compiler::before_after_sorter::{
    Constraint, Names, prefixed_error, resolve_container_aliases, targets,
};
use symfony_dependency_injection::compiler::{BeforeAfterSorter, CompilerPassInterface};
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, IdMap, Reference, Result};

use super::{pass, string_list};
use crate::dependency_injection::security_extension::string;

/// `FirewallListenerInterface::class`.
const FIREWALL_LISTENER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\FirewallListenerInterface";

/// `FirewallListenerOrder::class`.
const FIREWALL_LISTENER_ORDER: &str =
    "Symfony\\Component\\Security\\Http\\Attribute\\FirewallListenerOrder";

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
            sort_firewall_context_listeners(
                &firewall_context_definition,
                container,
                &firewall_name,
            )?;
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
    firewall_name: &str,
) -> Result<()> {
    let argument = definition.argument(0)?;
    let Some(listener_iterator_argument) = IteratorArgument::from_value(&argument) else {
        return Err(Error::invalid_argument(
            "The first argument of a firewall context must be an IteratorArgument.",
        ));
    };

    let mut listeners: Vec<Listener> = Vec::new();
    for reference in listener_iterator_argument.values().values() {
        let id = reference_id(reference);
        let priority = get_listener_priority(container, &id)?;
        listeners.push(Listener {
            reference: reference.clone(),
            id,
            priority,
        });
    }
    // usort() is stable since PHP 8.0.
    listeners.sort_by_key(|listener| std::cmp::Reverse(listener.priority));

    let logout_listener = definition
        .arguments()
        .get(&Key::Int(2))
        .filter(|value| Reference::from_value(value).is_some())
        .cloned();
    let listeners = apply_constraints(container, firewall_name, listeners, logout_listener)?;

    listener_iterator_argument.set_values(PhpArray::list(listeners));
    Ok(())
}

/// A listener of a firewall.
#[derive(Clone)]
struct Listener {
    reference: Value,
    id: String,
    priority: i64,
}

/// `getListenerPriority()`.
fn get_listener_priority(container: &mut ContainerBuilder, id: &str) -> Result<i64> {
    let def = container.get_definition(id)?;

    // We must assume that the class value has been correctly filled, even if the service is created by a factory
    let class = def.class();

    let Some(r) = container.get_reflection_class(class.as_deref(), true)? else {
        return Err(Error::invalid_argument(format!(
            "Class \"{}\" used for service \"{id}\" cannot be found.",
            class.unwrap_or_default()
        )));
    };

    if r.name != FIREWALL_LISTENER_INTERFACE
        && container
            .class_registry()
            .is_a(&r.name, FIREWALL_LISTENER_INTERFACE)
    {
        return get_priority(container, &r.name);
    }
    Ok(0)
}

/// The names of the two parameters of `#[FirewallListenerOrder]`.
const BEFORE: &str = "before";
const AFTER: &str = "after";

/// What `applyConstraints()` knows of the listeners of a firewall.
#[derive(Default)]
struct Items {
    /// The listener of each key: its service id, with a number after a `#`
    /// when the service is there more than once.
    references: IdMap<Listener>,
    constraints: IdMap<Constraint>,
    keys_by_id: IdMap<Vec<String>>,
    aliases: IdMap<Vec<String>>,
}

impl Items {
    /// Adds a listener with the names it answers to; gives its key.
    fn add(&mut self, container: &mut ContainerBuilder, listener: Listener) -> Result<String> {
        let id = listener.id.clone();
        let mut key = id.clone();
        let mut n = 1;
        while self.references.contains_key(&key) {
            key = format!("{id}#{n}");
            n += 1;
        }
        self.references.insert(key.as_str(), listener);

        let (ids, classes) = get_decoration_chain(container, &id)?;
        for name in ids {
            self.keys_by_id
                .get_or_insert_with(&name, Vec::new)
                .push(key.clone());
        }
        for class in classes {
            self.aliases
                .get_or_insert_with(&class.name, Vec::new)
                .push(key.clone());
            for attribute in &class.attributes {
                if attribute.class != FIREWALL_LISTENER_ORDER {
                    continue;
                }
                let of = |position, name| {
                    targets(attribute_argument(&attribute.arguments, position, name))
                };
                let (before, after) = (of(0, BEFORE), of(1, AFTER));
                if before.is_empty() && after.is_empty() {
                    continue;
                }
                let constraint = self
                    .constraints
                    .get_or_insert_with(&key, Constraint::default);
                constraint.before.extend(before);
                constraint.after.extend(after);
            }
        }
        Ok(key)
    }
}

/// `applyConstraints()`: reorders the listeners of a firewall so that their
/// `#[FirewallListenerOrder]` constraints are met.
///
/// A priority is never crossed. The logout listener can be targeted, at the
/// position where the firewall calls it.
fn apply_constraints(
    container: &mut ContainerBuilder,
    firewall_name: &str,
    listeners: Vec<Listener>,
    logout_listener: Option<Value>,
) -> Result<Vec<Value>> {
    let mut logout_position = None;
    let mut all = listeners.clone();
    if let Some(reference) = logout_listener {
        let id = reference_id(&reference);
        let priority = get_listener_priority(container, &id)?;
        // the firewall calls the logout listener before the first listener that has a lower priority
        let position = all
            .iter()
            .position(|listener| listener.priority < priority)
            .unwrap_or(all.len());
        all.insert(
            position,
            Listener {
                reference,
                id,
                priority,
            },
        );
        logout_position = Some(position);
    }

    let mut items = Items::default();
    let mut logout_key = None;
    for (position, listener) in all.into_iter().enumerate() {
        let key = items.add(container, listener)?;
        if logout_position == Some(position) {
            logout_key = Some(key);
        }
    }

    if items.constraints.is_empty() {
        return Ok(listeners.into_iter().map(|l| l.reference).collect());
    }

    // a container alias designates the listener it points to
    let names = Names {
        before: BEFORE,
        after: AFTER,
    };
    resolve_container_aliases(
        container,
        &items.constraints,
        &items.keys_by_id,
        names,
        |key| {
            items
                .references
                .get(key)
                .map_or_else(String::new, |listener| listener.id.clone())
        },
        &mut items.aliases,
    )?;

    let sorted = sort(&items, names, logout_key.as_deref()).map_err(|e| {
        prefixed_error(
            &format!("Cannot order the listeners of firewall \"{firewall_name}\": "),
            e,
        )
    })?;
    Ok(sorted
        .iter()
        .filter(|key| logout_key.as_ref() != Some(key))
        .filter_map(|key| items.references.get(key).map(|l| l.reference.clone()))
        .collect())
}

/// The keys in the order that the constraints need. A listener with the
/// priority of the logout listener cannot come after it.
fn sort(items: &Items, names: Names, logout_key: Option<&str>) -> Result<Vec<String>> {
    let mut priorities = IdMap::new();
    for (key, listener) in items.references.iter() {
        priorities.insert(key, Some(listener.priority));
    }
    let mut names_of = items.keys_by_id.clone();
    names_of.union(&items.aliases);

    let sorted: Vec<String> =
        BeforeAfterSorter::sort_with_priorities(&priorities, &items.constraints, &names_of, names)?
            .into_iter()
            .map(|(key, _)| key)
            .collect();

    if let Some(logout_key) = logout_key {
        let priority_of = |key: &str| priorities.get(key).copied().flatten();
        let logout_priority = priority_of(logout_key);
        let after_logout = sorted.iter().skip_while(|key| *key != logout_key).skip(1);
        for key in after_logout {
            if priority_of(key) == logout_priority {
                return Err(Error::invalid_argument(format!(
                    "\"{key}\" cannot run after \"{logout_key}\", because the firewall calls the logout listener after every listener of its priority ({}); lower the priority of \"{key}\" or drop the constraint.",
                    logout_priority.unwrap_or(0)
                )));
            }
        }
    }
    Ok(sorted)
}

/// `getDecorationChain()`: the service ids and the classes a listener
/// answers to, following the services it decorates.
fn get_decoration_chain(
    container: &mut ContainerBuilder,
    id: &str,
) -> Result<(Vec<String>, Vec<Arc<ClassMetadata>>)> {
    let mut ids: Vec<String> = Vec::new();
    let mut classes = Vec::new();
    let mut next = Some(id.to_owned());

    while let Some(id) = next.take() {
        if ids.contains(&id) || !container.has_definition(&id) {
            break;
        }
        ids.push(id.clone());
        let definition = container.get_definition(&id)?;

        if let Some(class) = container.get_reflection_class(definition.class().as_deref(), false)? {
            classes.push(class);
        }

        for decorator in definition.tag("container.decorator").values() {
            let Some(decorator) = decorator.as_array() else {
                continue;
            };
            let name = |key: &str| decorator.get(&Key::from(key)).map(string);
            ids.extend(name("id"));
            next = name("inner");
        }
    }

    Ok((ids, classes))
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
    Ok(php2rs_compatibility_tools::value::ops::to_int(&value))
}
