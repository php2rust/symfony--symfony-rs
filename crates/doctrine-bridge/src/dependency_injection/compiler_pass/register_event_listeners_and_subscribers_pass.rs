//! Port of Symfony\Bridge\Doctrine\DependencyInjection\CompilerPass\RegisterEventListenersAndSubscribersPass:
//! registers the services tagged `<prefix>.event_listener` with the
//! event manager of each connection.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge DependencyInjection/CompilerPass/RegisterEventListenersAndSubscribersPass.php

use std::collections::BTreeMap;

use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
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
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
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
    fn add_tagged_services(
        &mut self,
        container: &mut ContainerBuilder,
    ) -> Result<Vec<(String, PhpArray)>> {
        let mut listener_refs: Vec<(String, PhpArray)> = Vec::new();
        let mut manager_defs: Vec<(String, Definition, Option<String>)> = Vec::new();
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

                let (manager_def, manager_class) = if let Some((_, def, class)) =
                    manager_defs.iter().find(|(c, _, _)| *c == con)
                {
                    (def.clone(), class.clone())
                } else {
                    let manager_def = self.get_event_manager_def(container, &con)?;
                    let mut parent_def = manager_def.clone();
                    while parent_def.class().is_none() && parent_def.is_child() {
                        let parent = parent_def.parent().unwrap_or_default();
                        parent_def = container.find_definition(&parent)?;
                    }
                    let manager_class = match parent_def.class() {
                        Some(class) => Some(string(
                            &container
                                .get_parameter_bag()
                                .resolve_value(&Value::from(class), &[])?,
                        )),
                        None => None,
                    };
                    manager_defs.push((con.clone(), manager_def.clone(), manager_class.clone()));
                    (manager_def, manager_class)
                };

                let events = Value::Array(PhpArray::list([event.clone()]));
                if manager_class.as_deref() == Some(CONTAINER_AWARE_EVENT_MANAGER) {
                    let mut refs = manager_def
                        .arguments()
                        .get(&Key::Int(1))
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    let index = match listener_refs.iter().position(|(c, _)| *c == con) {
                        Some(index) => index,
                        None => {
                            listener_refs.push((con.clone(), PhpArray::new()));
                            listener_refs.len() - 1
                        }
                    };
                    listener_refs[index]
                        .1
                        .insert(id.as_str(), Value::from(Reference::new(id.clone())));
                    let _ = refs.push(Value::Array(PhpArray::list([
                        events,
                        Value::from(id.as_str()),
                    ])));
                    manager_def.set_argument(1, Value::Array(refs));
                } else {
                    manager_def.add_method_call(
                        "addEventListener",
                        PhpArray::list([events, Value::from(Reference::new(id.clone()))]),
                        false,
                    )?;
                }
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
                    .map_or(0, php_value::ops::to_int);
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
