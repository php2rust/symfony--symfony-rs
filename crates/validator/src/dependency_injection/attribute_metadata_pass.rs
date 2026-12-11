//! Port of Symfony\Component\Validator\DependencyInjection\AttributeMetadataPass.php:
//! gives `validator.builder` the classes tagged
//! `validator.attribute_metadata` (by the class whose metadata they
//! extend), as attribute mappings.
//!
//! Reflection reads the container's class registry: a member's
//! attributes are instances of `Constraint` when the registry says so.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator DependencyInjection/AttributeMetadataPass.php

use std::collections::BTreeMap;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, Visibility,
};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Result};

const CONSTRAINT: &str = "Symfony\\Component\\Validator\\Constraint";
const MAPPING_EXCEPTION: &str = "Symfony\\Component\\Validator\\Exception\\MappingException";

/// `final class AttributeMetadataPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AttributeMetadataPass;

impl AttributeMetadataPass {
    /// `AttributeMetadataPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\DependencyInjection\\AttributeMetadataPass";

    /// `new AttributeMetadataPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for AttributeMetadataPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("validator.builder") {
            return Ok(());
        }

        tag_classes_with_constraints_on_non_public_members(container)?;

        // $mappedClasses[$for][$class] = true, in insertion order.
        let mut mapped_classes: Vec<(String, Vec<String>)> = Vec::new();
        let definitions: Vec<_> = container
            .get_definitions()
            .iter()
            .map(|(_, definition)| definition.clone())
            .collect();
        for definition in definitions {
            if !definition.has_tag("validator.attribute_metadata") {
                continue;
            }
            let class = container
                .get_parameter_bag()
                .resolve_value(&Value::from(definition.class().unwrap_or_default()), &[])?;
            let class = super::string_of(&class);
            for attributes in definition.tag("validator.attribute_metadata").values() {
                let for_ = attributes
                    .as_array()
                    .and_then(|attributes| attributes.get(&Key::from("for")))
                    .filter(|value| !value.is_null())
                    .map_or_else(|| class.clone(), super::string_of);
                if class != for_ {
                    check_source_maps_to_target(container, &class, &for_)?;
                }

                match mapped_classes.iter_mut().find(|(f, _)| *f == for_) {
                    Some((_, classes)) => {
                        if !classes.contains(&class) {
                            classes.push(class.clone());
                        }
                    }
                    None => mapped_classes.push((for_, vec![class.clone()])),
                }
            }
        }

        if mapped_classes.is_empty() {
            return Ok(());
        }

        // ksort($mappedClasses)
        let mapped_classes: BTreeMap<Vec<u8>, (String, Vec<String>)> = mapped_classes
            .into_iter()
            .map(|(for_, classes)| (for_.clone().into_bytes(), (for_, classes)))
            .collect();
        let mappings: PhpArray = mapped_classes
            .into_values()
            .map(|(for_, classes)| {
                (
                    Key::from(for_),
                    Value::Array(PhpArray::list(classes.into_iter().map(Value::from))),
                )
            })
            .collect();

        container
            .get_definition("validator.builder")?
            .add_method_call("addAttributeMappings", php_array![mappings], false)?;
        Ok(())
    }
}

/// `checkSourceMapsToTarget($container, $source, $target)`: each member
/// `source` declares is declared by `target` too.
fn check_source_maps_to_target(
    container: &mut ContainerBuilder,
    source: &str,
    target: &str,
) -> Result<()> {
    let source = reflection_class(container, source)?;
    let target = reflection_class(container, target)?;

    for property in &source.properties {
        if !target.properties.iter().any(|p| p.name == property.name) {
            return Err(mapping_exception(format!(
                "The property \"{}\" on \"{}\" is not present on \"{}\".",
                property.name, source.name, target.name
            )));
        }
    }

    for method in &source.methods {
        if !target
            .methods
            .iter()
            .any(|m| m.name.eq_ignore_ascii_case(&method.name))
        {
            return Err(mapping_exception(format!(
                "The method \"{}\" on \"{}\" is not present on \"{}\".",
                method.name, source.name, target.name
            )));
        }
    }
    Ok(())
}

/// `$container->getReflectionClass($class)`, which throws for a class
/// that does not exist.
fn reflection_class(
    container: &mut ContainerBuilder,
    class: &str,
) -> Result<std::sync::Arc<ClassMetadata>> {
    container
        .get_reflection_class(Some(class), true)?
        .ok_or_else(|| {
            Error::new(
                ErrorKind::Other("ReflectionException".to_owned()),
                format!("Class \"{class}\" does not exist"),
            )
        })
}

fn mapping_exception(message: String) -> Error {
    Error::new(ErrorKind::Other(MAPPING_EXCEPTION.to_owned()), message)
}

/// Whether one of `attributes` is a `Constraint`
/// (`getAttributes(Constraint::class, \ReflectionAttribute::IS_INSTANCEOF)`).
fn has_constraint(registry: &ClassRegistry, attributes: &[AttributeMetadata]) -> bool {
    attributes
        .iter()
        .any(|attribute| registry.is_a(&attribute.class, CONSTRAINT))
}

/// Whether `class` has a protected or private member with a constraint
/// attribute: its non-static properties (and the protected ones of its
/// parents), its methods other than the constructor and destructor
/// (and the non-public ones of its parents).
fn has_constraints_on_non_public_members(registry: &ClassRegistry, class: &ClassMetadata) -> bool {
    let mut current = Some(std::sync::Arc::new(class.clone()));
    let mut own = true;
    while let Some(c) = current {
        let property = c.properties.iter().any(|property| {
            let visible = match property.visibility {
                Visibility::Public => false,
                Visibility::Protected => true,
                Visibility::Private => own,
            };
            visible && !property.is_static && has_constraint(registry, &property.attributes)
        });
        if property {
            return true;
        }
        current = c
            .parent
            .as_deref()
            .and_then(|parent| registry.class(parent));
        own = false;
    }

    let mut current = Some(std::sync::Arc::new(class.clone()));
    while let Some(c) = current {
        let method = c.methods.iter().any(|method| {
            method.visibility != Visibility::Public
                && !method.name.eq_ignore_ascii_case("__construct")
                && !method.name.eq_ignore_ascii_case("__destruct")
                && has_constraint(registry, &method.attributes)
        });
        if method {
            return true;
        }
        current = c
            .parent
            .as_deref()
            .and_then(|parent| registry.class(parent));
    }
    false
}

/// `tagClassesWithConstraintsOnNonPublicMembers($container)`: tags the
/// classes that have constraint attributes on non-public members only.
///
/// Attribute autoconfiguration looks at public members only, while the
/// attribute loader reads all of them.
fn tag_classes_with_constraints_on_non_public_members(
    container: &mut ContainerBuilder,
) -> Result<()> {
    if !container
        .get_attribute_autoconfigurators()
        .contains_key(CONSTRAINT)
    {
        return Ok(());
    }

    let definitions: Vec<_> = container
        .get_definitions()
        .iter()
        .map(|(_, definition)| definition.clone())
        .collect();
    for definition in definitions {
        if definition.has_tag("validator.attribute_metadata")
            || !definition.is_autoconfigured()
            || (definition.is_abstract() && !definition.has_tag("container.excluded"))
            || definition.has_tag("container.ignore_attributes")
        {
            continue;
        }
        let class = definition.class();
        let Some(class) = container.get_reflection_class(class.as_deref(), false)? else {
            continue;
        };

        // the resource registered by getReflectionClass() ignores private members
        container.add_object_resource(&class.name)?;

        let registry = container.class_registry();
        if has_constraints_on_non_public_members(&registry, &class) {
            definition.add_tag("validator.attribute_metadata", PhpArray::new());
        }
    }
    Ok(())
}
