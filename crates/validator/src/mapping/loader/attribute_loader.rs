//! Port of Symfony\Component\Validator\Mapping\Loader\AttributeLoader.php:
//! loads the metadata of a class from the attributes on the class, its
//! properties and its methods (see [`crate::php::attribute`]).
//!
//! A class mapped with `#[ExtendsValidationFor]` also gets the attributes
//! of the extension classes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/AttributeLoader.php

use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::Thrown;
use symfony_type_info::class_table;

use crate::ConstraintRef;
use crate::constraints::arguments::{self, Bound, Signature};
use crate::constraints::callback::{Callback, CallbackTarget};
use crate::constraints::group_sequence::GroupSequence;
use crate::constraints::group_sequence_provider::GroupSequenceProvider;
use crate::exception::{Class, Error};
use crate::mapping::class_metadata::ClassMetadata;
use crate::mapping::loader::LoaderInterface;
use crate::php::attribute::{self, Attribute};

/// `Symfony\Component\Validator\Constraint`.
const CONSTRAINT: &str = "Symfony\\Component\\Validator\\Constraint";

/// An attribute the loader reads, built (`newInstance()`).
enum Instance {
    GroupSequence(GroupSequence),
    GroupSequenceProvider(GroupSequenceProvider),
    Constraint(ConstraintRef),
}

/// `AttributeLoader`.
#[derive(Debug)]
pub struct AttributeLoader {
    allow_any_class: bool,
    /// Each target class and the classes whose attributes it gets.
    mapped_classes: RwLock<Vec<(String, Vec<String>)>>,
}

impl Default for AttributeLoader {
    fn default() -> Self {
        Self::new(true, Vec::new())
    }
}

impl AttributeLoader {
    /// `new AttributeLoader($allowAnyClass, $mappedClasses)`.
    pub fn new(allow_any_class: bool, mapped_classes: Vec<(String, Vec<String>)>) -> Self {
        Self {
            allow_any_class,
            mapped_classes: RwLock::new(mapped_classes),
        }
    }

    /// `getMappedClasses()`.
    pub fn get_mapped_classes(&self) -> Vec<String> {
        self.mapped_classes
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(class, _)| class.clone())
            .collect()
    }

    /// `$this->mappedClasses[$className] ??= $this->allowAnyClass ?
    /// [$className] : []`.
    fn source_classes(&self, class_name: &str) -> Vec<String> {
        let mut mapped = self
            .mapped_classes
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some((_, sources)) = mapped.iter().find(|(class, _)| class == class_name) {
            return sources.clone();
        }
        let sources = if self.allow_any_class {
            vec![class_name.to_owned()]
        } else {
            Vec::new()
        };
        mapped.push((class_name.to_owned(), sources.clone()));
        sources
    }
}

/// `new \ReflectionClass($class)`: the name as declared, and the class's
/// attributes.
fn reflection_class(class: &str) -> Result<(String, Arc<attribute::ClassAttributes>), Error> {
    let declared = class_table::get(class).map(|entry| entry.info.name.clone());
    let attributes = attribute::get(class);
    if declared.is_none() && attributes.is_none() {
        return Err(Error::php(Thrown::new(
            "ReflectionException",
            format!(
                "Class \"{}\" does not exist",
                class.trim_start_matches('\\')
            ),
            0,
        )));
    }
    Ok((
        declared.unwrap_or_else(|| class.trim_start_matches('\\').to_owned()),
        attributes.unwrap_or_default(),
    ))
}

/// `$attribute->newInstance()` for the attributes the loader reads.
fn new_instance(attribute: &Attribute) -> Result<Instance, Error> {
    let arguments = attribute.get_arguments()?;
    if attribute.name.eq_ignore_ascii_case(GroupSequence::CLASS) {
        let mut bound = Bound::bind(
            Signature {
                class: GroupSequence::CLASS,
                parameters: &["groups", "cascadeCurrentGroup"],
                required: 1,
            },
            arguments,
        )?;
        let groups = bound.take("groups");
        let sequence = GroupSequence::from_value(&groups).ok_or_else(|| {
            Error::php(Thrown::new(
                "TypeError",
                format!(
                    "{}::__construct(): Argument #1 ($groups) must be of type array, {} given",
                    GroupSequence::CLASS,
                    groups.debug_type()
                ),
                0,
            ))
        })?;
        let cascade_current_group = bound.bool("cascadeCurrentGroup")?.unwrap_or(false);
        return Ok(Instance::GroupSequence(
            sequence.with_cascade_current_group(cascade_current_group),
        ));
    }
    if attribute
        .name
        .eq_ignore_ascii_case(GroupSequenceProvider::CLASS)
    {
        let mut bound = Bound::bind(
            Signature {
                class: GroupSequenceProvider::CLASS,
                parameters: &["provider", "cascadeCurrentGroup"],
                required: 0,
            },
            arguments,
        )?;
        let provider = GroupSequenceProvider::new(bound.string("provider")?);
        let cascade_current_group = bound.bool("cascadeCurrentGroup")?.unwrap_or(false);
        return Ok(Instance::GroupSequenceProvider(
            provider.with_cascade_current_group(cascade_current_group),
        ));
    }
    arguments::new_constraint(&attribute.name, arguments).map(Instance::Constraint)
}

/// Whether `class` is a constraint class (`IS_INSTANCEOF Constraint`).
fn is_constraint(class: &str) -> bool {
    arguments::is_constraint_class(class) || class_table::is_a(class, CONSTRAINT)
}

/// `getAttributes($reflection)`: the group sequences, then the group
/// sequence providers, then the constraints, each in declaration order.
fn get_attributes(attributes: &[Attribute]) -> Result<Vec<Instance>, Error> {
    let group_sequences = attributes
        .iter()
        .filter(|a| a.name.eq_ignore_ascii_case(GroupSequence::CLASS));
    let providers = attributes
        .iter()
        .filter(|a| a.name.eq_ignore_ascii_case(GroupSequenceProvider::CLASS));
    let constraints = attributes.iter().filter(|a| is_constraint(&a.name));
    group_sequences
        .chain(providers)
        .chain(constraints)
        .map(new_instance)
        .collect()
}

/// `lcfirst($text)`.
fn lcfirst(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        let mut out = first.to_ascii_lowercase().to_string();
        out.push_str(chars.as_str());
        out
    })
}

/// `preg_match('/^(get|is|has)(.+)$/i', $method, $matches)`: the
/// property, `$matches[2]`.
fn getter_property(method: &str) -> Option<&str> {
    ["get", "is", "has"].iter().find_map(|prefix| {
        let head = method.get(..prefix.len())?;
        let rest = &method[prefix.len()..];
        (head.eq_ignore_ascii_case(prefix) && !rest.is_empty()).then_some(rest)
    })
}

fn do_load_class_metadata(source: &str, metadata: &mut ClassMetadata) -> Result<bool, Error> {
    let (class_name, attributes) = reflection_class(source)?;
    let mut success = false;

    for instance in get_attributes(&attributes.class)? {
        match instance {
            Instance::GroupSequence(sequence) => {
                metadata.set_group_sequence(sequence)?;
            }
            Instance::GroupSequenceProvider(provider) => {
                metadata.set_group_provider(provider.provider);
                metadata.set_cascade_current_group(provider.cascade_current_group);
                metadata.set_group_sequence_provider(true)?;
            }
            Instance::Constraint(constraint) => {
                metadata.add_constraint(constraint)?;
            }
        }
        success = true;
    }

    for (property, list) in &attributes.properties {
        for instance in get_attributes(list)? {
            if let Instance::Constraint(constraint) = instance {
                metadata.add_property_constraint(property, constraint)?;
            }
            success = true;
        }
    }

    for (method, list) in &attributes.methods {
        for instance in get_attributes(list)? {
            if let Instance::Constraint(constraint) = instance {
                if let Some(callback) = constraint.downcast_ref::<Callback>() {
                    // $constraint->callback = $method->getName();
                    let mut callback = callback.clone();
                    callback.callback = CallbackTarget::Method(method.clone());
                    metadata.add_constraint(Arc::new(callback))?;
                } else if let Some(property) = getter_property(method) {
                    metadata.add_getter_method_constraint(
                        &lcfirst(property),
                        method,
                        constraint,
                    )?;
                } else {
                    return Err(Error::new(
                        Class::Mapping,
                        format!(
                            "The constraint on \"{class_name}::{method}()\" cannot be added. Constraints can only be added on methods beginning with \"get\", \"is\" or \"has\"."
                        ),
                    ));
                }
            }
            success = true;
        }
    }

    Ok(success)
}

impl LoaderInterface for AttributeLoader {
    fn mapped_classes(&self) -> Option<Result<Vec<String>, Error>> {
        Some(Ok(self.get_mapped_classes()))
    }

    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        let class_name = metadata.get_class_name().to_owned();
        let mut source_classes = self.source_classes(&class_name);
        if source_classes.is_empty() {
            return Ok(false);
        }

        // When a class is the target of #[ExtendsValidationFor], its mapping only lists the
        // extension classes. The target's own constraints must still be loaded and merged,
        // so make sure the class is always part of its own source classes.
        if !source_classes.contains(&class_name) {
            source_classes.insert(0, class_name);
        }

        let mut success = false;
        for source in &source_classes {
            success = do_load_class_metadata(source, metadata)? || success;
        }
        Ok(success)
    }
}
