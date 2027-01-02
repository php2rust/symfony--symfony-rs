//! Port of Symfony\Component\DependencyInjection\Compiler\ResolveTaggedClassMapArgumentPass.php:
//! gives each [`TaggedClassMapArgument`] the classes that have its
//! resource tag, sorted as the tagged services are.
//!
//! Upstream: symfony/dependency-injection Compiler/ResolveTaggedClassMapArgumentPass.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::abstract_recursive_pass::{
    AbstractRecursivePass, RecursivePassState, recursive_process,
};
use super::before_after_sorter::{Constraint, targets};
use super::compiler_pass_interface::CompilerPassInterface;
use super::priority_tagged_service_trait::{
    AS_TAGGED_ITEM, Found, apply_constraints, class_attributes, spaceship,
};
use crate::argument::TaggedClassMapArgument;
use crate::attribute::as_tagged_item;
use crate::container_builder::ContainerBuilder;
use crate::exception::Result;
use crate::id_map::IdMap;

/// `ResolveTaggedClassMapArgumentPass`.
#[derive(Debug, Clone)]
pub struct ResolveTaggedClassMapArgumentPass {
    state: RecursivePassState,
}

impl Default for ResolveTaggedClassMapArgumentPass {
    fn default() -> Self {
        Self::new()
    }
}

impl ResolveTaggedClassMapArgumentPass {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Compiler\\ResolveTaggedClassMapArgumentPass";

    pub fn new() -> Self {
        let mut state = RecursivePassState::default();
        state.skip_scalars = true;
        Self { state }
    }
}

fn non_null(value: Value) -> Option<Value> {
    Some(value).filter(|v| !v.is_null())
}

/// The `index => class` map of `argument`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
fn class_map(
    container: &mut ContainerBuilder,
    argument: &TaggedClassMapArgument,
) -> Result<PhpArray> {
    let index_attribute = argument.index_attribute();
    let exclude = argument.exclude();
    let tag = argument.tag();
    let mut resources: Vec<Found> = Vec::new();
    let mut classes_by_id: IdMap<Vec<String>> = IdMap::new();
    let mut constrained = false;

    let tagged = container.find_tagged_resource_ids(&tag, false)?;
    for (resource_id, attributes) in tagged.iter() {
        let definition = container.get_definition(resource_id)?;
        if definition.is_abstract() {
            continue;
        }

        let class = definition.class();
        if class.as_ref().is_some_and(|c| exclude.contains(c)) {
            continue;
        }

        let mut default_index: Option<Value> = None;
        let mut default_priority: Option<Value> = None;
        let mut default_before: Option<Value> = None;
        let mut default_after: Option<Value> = None;
        classes_by_id.insert(resource_id, class.iter().cloned().collect());

        let mut php_attributes: Vec<Value> = Vec::new();
        if definition.is_autoconfigured()
            && !definition.has_tag("container.ignore_attributes")
            && let Some(r) = container.get_reflection_class(class.as_deref(), true)?
        {
            for (i, attribute) in class_attributes(&r, AS_TAGGED_ITEM).enumerate() {
                let as_tagged_item::Arguments {
                    index,
                    priority,
                    before,
                    after,
                } = as_tagged_item::Arguments::from_attribute(attribute);
                let mut entry = PhpArray::new();
                entry.insert("priority", priority.clone());
                entry.insert("before", before.clone());
                entry.insert("after", after.clone());
                entry.insert(index_attribute.as_str(), index.clone());
                php_attributes.push(Value::Array(entry));
                if i == 0 {
                    default_priority = non_null(priority);
                    default_index = non_null(index);
                }
                default_before = default_before.or_else(|| non_null(before));
                default_after = default_after.or_else(|| non_null(after));
            }
        }
        if php_attributes.len() <= 1 {
            php_attributes.clear();
        }

        let mut attributes: Vec<Value> = attributes.values().cloned().collect();
        let mut i = 0;
        while i < attributes.len() {
            if !attributes[i].is_truthy() && !php_attributes.is_empty() {
                attributes.splice(i..=i, php_attributes.iter().cloned());
                continue;
            }
            let attribute = attributes[i].as_array().cloned().unwrap_or_default();
            let given = |key: &str| {
                attribute
                    .get(&Key::from(key))
                    .filter(|v| !v.is_null())
                    .cloned()
            };

            // null stays null: a resource that declared no priority is placed by its "before"/"after" constraints
            let priority = given("priority").or_else(|| default_priority.clone());
            let index = match given(&index_attribute) {
                Some(index) => container.get_parameter_bag().resolve_value(&index, &[])?,
                None => default_index
                    .clone()
                    .unwrap_or_else(|| class.as_deref().map_or(Value::Null, Value::from)),
            };
            let constraint = Constraint {
                before: targets(
                    attribute
                        .get(&Key::from("before"))
                        .or(default_before.as_ref()),
                ),
                after: targets(
                    attribute
                        .get(&Key::from("after"))
                        .or(default_after.as_ref()),
                ),
            };
            constrained |= !constraint.is_empty();

            resources.push(Found {
                declared: priority.is_some(),
                priority: priority.unwrap_or(Value::Int(0)),
                position: i,
                index: Some(index),
                service_id: resource_id.to_string(),
                class: class.clone(),
                constraint,
            });
            i += 1;
        }
    }

    resources.sort_by(|a, b| {
        spaceship(&b.priority, &a.priority).then_with(|| a.position.cmp(&b.position))
    });

    if constrained {
        resources = apply_constraints(resources, &classes_by_id, &tag, container)?;
    }

    let mut map = PhpArray::new();
    for resource in resources {
        let index = resource.index.unwrap_or_default();
        let key = Key::from_value(&index).unwrap_or_else(|| Key::from(""));
        if !map.contains_key(&key) {
            map.insert(
                key,
                resource.class.as_deref().map_or(Value::Null, Value::from),
            );
        }
    }
    Ok(map)
}

impl CompilerPassInterface for ResolveTaggedClassMapArgumentPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        recursive_process(self, container)
    }
}

impl AbstractRecursivePass for ResolveTaggedClassMapArgumentPass {
    fn state(&mut self) -> &mut RecursivePassState {
        &mut self.state
    }

    fn process_value(
        &mut self,
        container: &mut ContainerBuilder,
        value: Value,
        is_root: bool,
    ) -> Result<Value> {
        let Some(argument) = TaggedClassMapArgument::from_value(&value) else {
            return self.parent_process_value(container, value, is_root);
        };
        let map = class_map(container, &argument)?;
        argument.set_values(map);
        Ok(value)
    }
}
