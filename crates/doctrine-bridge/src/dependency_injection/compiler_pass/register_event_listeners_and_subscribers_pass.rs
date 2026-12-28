//! Port of Symfony\Bridge\Doctrine\DependencyInjection\CompilerPass\RegisterEventListenersAndSubscribersPass:
//! registers the services tagged `<prefix>.event_listener` with the
//! event manager of each connection.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge DependencyInjection/CompilerPass/RegisterEventListenersAndSubscribersPass.php

use std::collections::BTreeMap;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::before_after_sorter::{
    BeforeAfterSorter, Constraint, Names, constraint_of, prefixed_error, resolve_container_aliases,
};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
use symfony_dependency_injection::id_map::IdMap;
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Reference, Result};

/// `Symfony\Bridge\Doctrine\ContainerAwareEventManager::class`.
const CONTAINER_AWARE_EVENT_MANAGER: &str = "Symfony\\Bridge\\Doctrine\\ContainerAwareEventManager";

/// `class RegisterEventListenersAndSubscribersPass implements CompilerPassInterface`.
#[derive(Debug, Clone)]
pub struct RegisterEventListenersAndSubscribersPass {
    connections_parameter: String,
    manager_template: String,
    tag_prefix: String,
    connections: PhpArray,
    event_managers: Vec<(String, Definition)>,
}

/// A value as a string (PHP's string conversion of a scalar).
fn string(v: &Value) -> String {
    v.to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// A listener of one event on one connection.
#[derive(Debug, Clone)]
struct Registration {
    connection: String,
    id: String,
    event: Value,
    priority: Option<i64>,
    constraint: Constraint,
}

/// `getClass($container, $definition)`: the class of the definition or of
/// its nearest parent that has one.
fn get_class(container: &ContainerBuilder, definition: &Definition) -> Result<Option<String>> {
    let mut definition = definition.clone();
    while definition.class().is_none() && definition.is_child() {
        definition = container.find_definition(&definition.parent().unwrap_or_default())?;
    }
    definition
        .class()
        .map(|class| {
            Ok(string(
                &container
                    .get_parameter_bag()
                    .resolve_value(&Value::from(class), &[])?,
            ))
        })
        .transpose()
}

/// `sortByConstraints($container, $registrations, $group)`: reorders the
/// listeners of one event on one connection so that their
/// "before"/"after" constraints are met; `None` when they have none.
///
/// A declared priority is never crossed; a listener without one is placed
/// by its constraints.
fn sort_by_constraints(
    container: &ContainerBuilder,
    group: &[Registration],
) -> Result<Option<Vec<Registration>>> {
    let mut registrations: IdMap<Registration> = IdMap::new();
    let mut priorities = IdMap::new();
    let mut constraints = IdMap::new();
    let mut keys_by_id: IdMap<Vec<String>> = IdMap::new();

    for registration in group {
        // keys show up in error messages: the service id, then a counter when it listens more than once
        let mut key = registration.id.clone();
        let mut n = 1;
        while registrations.contains_key(&key) {
            key = format!("{}#{n}", registration.id);
            n += 1;
        }

        priorities.insert(key.as_str(), registration.priority);
        keys_by_id
            .get_or_insert_with(&registration.id, Vec::new)
            .push(key.clone());
        if !registration.constraint.is_empty() {
            constraints.insert(key.as_str(), registration.constraint.clone());
        }
        registrations.insert(key, registration.clone());
    }

    let Some(first) = group.first().filter(|_| !constraints.is_empty()) else {
        return Ok(None);
    };

    let mut classes: IdMap<Vec<String>> = IdMap::new();
    for (key, registration) in registrations.iter() {
        if let Some(class) = get_class(container, &container.get_definition(&registration.id)?)?
            .filter(|class| !class.is_empty())
        {
            classes
                .get_or_insert_with(&class, Vec::new)
                .push(key.to_owned());
        }
    }

    // a container alias designates the registrations of the service it points to
    let mut aliases = IdMap::new();
    resolve_container_aliases(
        container,
        &constraints,
        &keys_by_id,
        Names::default(),
        |key| {
            registrations
                .get(key)
                .map_or_default(|registration| registration.id.clone())
        },
        &mut aliases,
    )?;
    // a service id always designates its own registrations, whatever class it shares a name with
    aliases.union(&keys_by_id);
    aliases.union(&classes);

    let sorted = BeforeAfterSorter::sort_with_priorities(
        &priorities,
        &constraints,
        &aliases,
        Names::default(),
    )
    .map_err(|error| {
        prefixed_error(
            &format!(
                "Cannot order the listeners of event \"{}\" on connection \"{}\": ",
                string(&first.event),
                first.connection
            ),
            error,
        )
    })?;

    Ok(Some(
        sorted
            .iter()
            .filter_map(|(key, _)| registrations.get(key).cloned())
            .collect(),
    ))
}

impl RegisterEventListenersAndSubscribersPass {
    /// `RegisterEventListenersAndSubscribersPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Doctrine\\DependencyInjection\\CompilerPass\\RegisterEventListenersAndSubscribersPass";

    /// `new RegisterEventListenersAndSubscribersPass($connectionsParameter,
    /// $managerTemplate, $tagPrefix)`: `$managerTemplate` is the
    /// `sprintf()` template of the event manager's service id for a
    /// connection name (`%s`).
    pub fn new(connections_parameter: &str, manager_template: &str, tag_prefix: &str) -> Self {
        Self {
            connections_parameter: connections_parameter.to_owned(),
            manager_template: manager_template.to_owned(),
            tag_prefix: tag_prefix.to_owned(),
            connections: PhpArray::new(),
            event_managers: Vec::new(),
        }
    }

    /// `addTaggedServices($container)`: the listener references by
    /// connection.
    #[expect(clippy::too_many_lines, reason = "one step per kind of tag, as in PHP")]
    fn add_tagged_services(
        &mut self,
        container: &mut ContainerBuilder,
    ) -> Result<Vec<(String, PhpArray)>> {
        let mut listener_refs: Vec<(String, PhpArray)> = Vec::new();
        let mut registrations: Vec<Registration> = Vec::new();
        let mut groups: Vec<((String, String), Vec<usize>)> = Vec::new();
        let mut manager_defs: Vec<(String, Definition, bool)> = Vec::new();
        for (id, tag) in self.find_and_sort_tags(container)? {
            let connection = tag.get(&Key::from("connection")).filter(|c| !c.is_null());
            let connections: Vec<String> = match connection {
                Some(connection) => vec![string(
                    &container
                        .get_parameter_bag()
                        .resolve_value(connection, &[])?,
                )],
                None => self
                    .connections
                    .keys()
                    .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
                    .collect(),
            };
            let Some(event) = tag
                .get(&Key::from("event"))
                .filter(|e| !e.is_null())
                .cloned()
            else {
                return Err(Error::invalid_argument(format!(
                    "Doctrine event listener \"{id}\" must specify the \"event\" attribute."
                )));
            };
            for con in connections {
                if self
                    .connections
                    .get(&Key::from(con.as_str()))
                    .is_none_or(Value::is_null)
                {
                    let names: Vec<String> = self
                        .connections
                        .keys()
                        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
                        .collect();
                    return Err(Error::runtime(format!(
                        "The Doctrine connection \"{con}\" referenced in service \"{id}\" does not exist. Available connections names: \"{}\".",
                        names.join("\", \"")
                    )));
                }

                let is_container_aware = if let Some((_, _, is_container_aware)) =
                    manager_defs.iter().find(|(c, _, _)| *c == con)
                {
                    *is_container_aware
                } else {
                    let manager_def = self.get_event_manager_def(container, &con)?;
                    let is_container_aware = get_class(container, &manager_def)?.as_deref()
                        == Some(CONTAINER_AWARE_EVENT_MANAGER);
                    manager_defs.push((con.clone(), manager_def, is_container_aware));
                    is_container_aware
                };

                if is_container_aware {
                    let index =
                        if let Some(index) = listener_refs.iter().position(|(c, _)| *c == con) {
                            index
                        } else {
                            listener_refs.push((con.clone(), PhpArray::new()));
                            listener_refs.len() - 1
                        };
                    listener_refs[index]
                        .1
                        .insert(id.as_str(), Value::from(Reference::new(id.clone())));
                }

                let group = (con.clone(), string(&event));
                match groups.iter_mut().find(|(key, _)| *key == group) {
                    Some((_, indexes)) => indexes.push(registrations.len()),
                    None => groups.push((group, vec![registrations.len()])),
                }
                registrations.push(Registration {
                    connection: con,
                    id: id.clone(),
                    event: event.clone(),
                    priority: tag
                        .get(&Key::from("priority"))
                        .filter(|priority| !priority.is_null())
                        .map(php2rs_compatibility_tools::value::ops::to_int),
                    constraint: constraint_of(&tag, Names::default()),
                });
            }
        }

        // the event managers keep the registration order of each event, so each group is reordered within its own slots
        for (_, indexes) in &groups {
            let group: Vec<Registration> = indexes
                .iter()
                .filter_map(|&index| registrations.get(index).cloned())
                .collect();
            for (&index, registration) in indexes
                .iter()
                .zip(sort_by_constraints(container, &group)?.unwrap_or_default())
            {
                registrations[index] = registration;
            }
        }

        for registration in registrations {
            let Some((_, manager_def, is_container_aware)) = manager_defs
                .iter()
                .find(|(connection, _, _)| *connection == registration.connection)
            else {
                continue;
            };
            let events = Value::Array(PhpArray::list([registration.event]));
            if *is_container_aware {
                let mut refs = manager_def
                    .arguments()
                    .get(&Key::Int(1))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let _ = refs.push(Value::Array(PhpArray::list([
                    events,
                    Value::from(registration.id.as_str()),
                ])));
                manager_def.set_argument(1, Value::Array(refs));
            } else {
                manager_def.add_method_call(
                    "addEventListener",
                    PhpArray::list([events, Value::from(Reference::new(registration.id))]),
                    false,
                )?;
            }
        }

        Ok(listener_refs)
    }

    /// `getEventManagerDef($container, $name)`.
    fn get_event_manager_def(
        &mut self,
        container: &ContainerBuilder,
        name: &str,
    ) -> Result<Definition> {
        if let Some((_, def)) = self.event_managers.iter().find(|(n, _)| n == name) {
            return Ok(def.clone());
        }
        let def = container.get_definition(&self.manager_template.replacen("%s", name, 1))?;
        self.event_managers.push((name.to_owned(), def.clone()));
        Ok(def)
    }

    /// `findAndSortTags($container)`: the tags of `<prefix>.event_listener`
    /// by priority, highest first, in the order they were added within a
    /// priority.
    fn find_and_sort_tags(
        &self,
        container: &mut ContainerBuilder,
    ) -> Result<Vec<(String, PhpArray)>> {
        let mut sorted_tags: BTreeMap<i64, Vec<(String, PhpArray)>> = BTreeMap::new();

        let tagged = container
            .find_tagged_service_ids(&format!("{}.event_listener", self.tag_prefix), true)?;
        for (service_id, tags) in tagged.iter() {
            for attributes in tags.values() {
                let attributes = attributes.as_array().cloned().unwrap_or_default();
                let priority = attributes
                    .get(&Key::from("priority"))
                    .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
                sorted_tags
                    .entry(priority)
                    .or_default()
                    .push((service_id.to_owned(), attributes));
            }
        }

        // krsort()
        Ok(sorted_tags
            .into_iter()
            .rev()
            .flat_map(|(_, tags)| tags)
            .collect())
    }
}

impl CompilerPassInterface for RegisterEventListenersAndSubscribersPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_parameter(&self.connections_parameter) {
            return Ok(());
        }

        self.connections = container
            .get_parameter(&self.connections_parameter)?
            .as_array()
            .cloned()
            .unwrap_or_default();
        let listener_refs = self.add_tagged_services(container)?;

        // replace service container argument of event managers with smaller service locator
        // so services can even remain private
        for (connection, refs) in listener_refs {
            let locator = ServiceLocatorTagPass::register(container, &refs, None)?;
            self.get_event_manager_def(container, &connection)?
                .replace_argument(0, locator)?;
        }
        Ok(())
    }
}
