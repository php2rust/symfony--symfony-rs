//! Port of Symfony\Component\DependencyInjection\Compiler\AutowireRequiredPropertiesPass.php:
//! looks for definitions with autowiring enabled and registers their
//! corresponding `#[Required]` properties.
//!
//! `getProperties()` reads the class metadata: a class's properties come
//! first, then the non-private ones it inherits. A readonly property
//! without a declared set visibility is `protected(set)`, as in PHP.
//!
//! `$attribute->newInstance()` is [`crate::attribute::new_instance`].
//!
//! Upstream: symfony/dependency-injection Compiler/AutowireRequiredPropertiesPass.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::abstract_recursive_pass::{
    AbstractRecursivePass, RecursivePassState, recursive_process,
};
use super::autowire_required_methods_pass::REQUIRED;
use super::compiler_pass_interface::CompilerPassInterface;
use crate::attribute::{AUTOWIRE, AUTOWIRE_DECORATED, TARGET, attribute_is_a, new_instance};
use crate::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, PropertyMetadata, Visibility,
};
use crate::container_builder::ContainerBuilder;
use crate::container_interface::InvalidBehavior;
use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::reference::Reference;

/// `AutowireRequiredPropertiesPass`.
#[derive(Debug, Clone)]
pub struct AutowireRequiredPropertiesPass {
    state: RecursivePassState,
}

impl Default for AutowireRequiredPropertiesPass {
    fn default() -> Self {
        Self::new()
    }
}

impl AutowireRequiredPropertiesPass {
    pub fn new() -> Self {
        let mut state = RecursivePassState::default();
        state.skip_scalars = true;
        Self { state }
    }
}

fn key(class: &str) -> String {
    class.trim_start_matches('\\').to_ascii_lowercase()
}

/// `$r->getAttributes($class)`, or with `\ReflectionAttribute::IS_INSTANCEOF`
/// when `instance_of` is set.
pub fn attributes_of<'a>(
    registry: &'a ClassRegistry,
    attributes: &'a [AttributeMetadata],
    class: &'a str,
    instance_of: bool,
) -> impl Iterator<Item = &'a AttributeMetadata> {
    attributes.iter().filter(move |a| {
        key(&a.class) == key(class)
            || (instance_of
                && (attribute_is_a(registry, &a.class, class) || registry.is_a(&a.class, class)))
    })
}

/// `$r->getProperties()`.
pub fn class_properties(registry: &ClassRegistry, class: &ClassMetadata) -> Vec<PropertyMetadata> {
    let mut properties: Vec<PropertyMetadata> = class.properties.clone();
    let mut current = class.parent.as_deref().and_then(|p| registry.class(p));
    while let Some(c) = current {
        for property in &c.properties {
            if property.visibility != Visibility::Private
                && !properties.iter().any(|p| p.name == property.name)
            {
                properties.push(property.clone());
            }
        }
        current = c.parent.as_deref().and_then(|p| registry.class(p));
    }
    properties
}

/// `$type instanceof \ReflectionNamedType ? $type->getName() : null`.
pub fn named_type(type_: Option<&str>) -> Option<&str> {
    let type_ = type_?.trim();
    if type_.contains(['|', '&', '(']) {
        return None;
    }
    Some(type_.trim_prefix('?'))
}

impl CompilerPassInterface for AutowireRequiredPropertiesPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\AutowireRequiredPropertiesPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        recursive_process(self, container)
    }
}

impl AbstractRecursivePass for AutowireRequiredPropertiesPass {
    fn state(&mut self) -> &mut RecursivePassState {
        &mut self.state
    }

    fn process_value(
        &mut self,
        container: &mut ContainerBuilder,
        value: Value,
        is_root: bool,
    ) -> Result<Value> {
        let value = self.parent_process_value(container, value, is_root)?;

        let Some(definition) = Definition::from_value(&value) else {
            return Ok(value);
        };
        let Some(class) = definition.class().filter(|c| !c.is_empty() && c != "0") else {
            return Ok(value);
        };
        if !definition.is_autowired() || definition.is_abstract() {
            return Ok(value);
        }
        let Some(reflection_class) = container.get_reflection_class(Some(&class), false)? else {
            return Ok(value);
        };
        let registry = container.class_registry();

        let properties = definition.properties();
        for property in class_properties(&registry, &reflection_class) {
            let Some(type_) = named_type(property.type_.as_deref()) else {
                continue;
            };
            if attributes_of(&registry, &property.attributes, REQUIRED, false)
                .next()
                .is_none()
            {
                continue;
            }
            let name = property.name.as_str();
            if properties.contains_key(&Key::from(name)) {
                continue;
            }
            let set_visibility = property.set_visibility.or(if property.is_readonly {
                Some(Visibility::Protected)
            } else {
                None
            });
            if matches!(
                set_visibility,
                Some(Visibility::Private | Visibility::Protected)
            ) || property.visibility != Visibility::Public
            {
                return Err(Error::invalid_argument(format!(
                    "Cannot autowire non-public(set) property \"{}::${name}\" with #[{REQUIRED}].",
                    reflection_class.name
                )));
            }

            let mut attributes = Vec::new();
            for attribute in attributes_of(&registry, &property.attributes, AUTOWIRE, true)
                .chain(attributes_of(
                    &registry,
                    &property.attributes,
                    AUTOWIRE_DECORATED,
                    false,
                ))
                .chain(attributes_of(
                    &registry,
                    &property.attributes,
                    TARGET,
                    false,
                ))
            {
                attributes.push(new_instance(attribute)?);
            }
            definition.set_property(
                name,
                Reference::typed(
                    type_,
                    type_,
                    InvalidBehavior::Exception,
                    Some(name.to_string()),
                    PhpArray::list(attributes),
                ),
            );
        }

        Ok(value)
    }
}
