//! Port of Symfony\Component\Serializer\Mapping\Loader\AttributeLoader.php:
//! reads the component's attributes on a class, its properties and its
//! methods.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/Loader/AttributeLoader.php

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError, RwLock};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_compatibility_tools::value::reflection::ClassInfo;

use crate::attribute::{self, SerializerAttribute};
use crate::exception::{Class, Error};
use crate::mapping::loader::accessor_collision_resolver::{
    declaring_class, get_attribute_name_from_accessor, has_attribute_name_collision,
    has_property_for_accessor, has_public_property_for_accessor, required_parameters,
};
use crate::mapping::loader::{LoaderChainAwareInterface, LoaderInterface};
use crate::mapping::{AttributeMetadata, ClassDiscriminatorMapping, ClassMetadata};
use crate::php::attribute::{self as declared, Attribute};
use crate::{Result, php};

/// The repeatable attributes of the component.
const REPEATABLE: [&str; 4] = [
    "Symfony\\Component\\Serializer\\Attribute\\Context",
    "Symfony\\Component\\Serializer\\Attribute\\DiscriminatorMapType",
    "Symfony\\Component\\Serializer\\Attribute\\SerializedName",
    "Symfony\\Component\\Serializer\\Attribute\\SerializedPath",
];

/// Class => (type => mapped class): the classes contributed to the
/// discriminator maps.
pub type DiscriminatorMapTypes = Vec<(String, Vec<(String, String)>)>;

/// Whether `name` is one of the component's own attribute classes, whose
/// `#[\Attribute]` flags are known (a user subclass declares its own).
fn is_component_attribute(name: &str) -> bool {
    name.get(..attribute::NAMESPACE.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(attribute::NAMESPACE))
        && SerializerAttribute::known_class(name).is_some()
}

/// `AttributeLoader`.
#[derive(Debug)]
pub struct AttributeLoader {
    allow_any_class: bool,
    /// class => the classes whose attributes it takes.
    mapped_classes: RwLock<Vec<(String, Vec<String>)>>,
    discriminator_map_types: Option<DiscriminatorMapTypes>,
    /// `$deferredDiscriminatorMapTypes`: the types to add once the loader
    /// chain has run, for each metadata being loaded by a chain (upstream
    /// has a `\WeakMap`). [`metadata_id`] names the metadata.
    deferred: Mutex<HashMap<usize, DeferredTypes>>,
}

/// The discriminator types (type, class) that wait for validation.
type DeferredTypes = Vec<(String, String)>;

/// `spl_object_id($metadata)`: the address of the metadata, which a loader
/// chain borrows from `prepareLoading()` to `finalizeLoading()`.
fn metadata_id(metadata: &ClassMetadata) -> usize {
    std::ptr::from_ref(metadata).addr()
}

impl Default for AttributeLoader {
    fn default() -> Self {
        Self::new(true, Vec::new())
    }
}

/// Where an attribute was found, for messages.
enum Reflector<'a> {
    Class(&'a str),
    Method(&'a str, &'a str),
    Property(&'a str, &'a str),
}

impl AttributeLoader {
    /// `new AttributeLoader($allowAnyClass, $mappedClasses)`.
    pub fn new(allow_any_class: bool, mapped_classes: Vec<(String, Vec<String>)>) -> Self {
        Self {
            allow_any_class,
            mapped_classes: RwLock::new(mapped_classes),
            discriminator_map_types: None,
            deferred: Mutex::new(HashMap::new()),
        }
    }

    /// The `$discriminatorMapTypes` argument: the registry of classes
    /// contributed to discriminator maps, or `None` when contributions
    /// are not wired at all.
    #[must_use]
    pub fn with_discriminator_map_types(
        mut self,
        discriminator_map_types: Option<DiscriminatorMapTypes>,
    ) -> Self {
        self.discriminator_map_types = discriminator_map_types;
        self
    }

    /// `getMappedClasses()`.
    pub fn get_mapped_classes(&self) -> Vec<String> {
        let mut classes: Vec<String> = self
            .mapped_classes
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(class, _)| class.clone())
            .collect();
        for (class, _) in self.discriminator_map_types.iter().flatten() {
            if !classes.contains(class) {
                classes.push(class.clone());
            }
        }
        classes
    }

    /// `$this->discriminatorMapTypes[$class] ?? []`.
    fn discriminator_map_types_of(&self, class: &str) -> &[(String, String)] {
        self.discriminator_map_types
            .iter()
            .flatten()
            .find(|(c, _)| c == class)
            .map_or(&[], |(_, types)| types)
    }

    /// `validateDiscriminatorMap($classMetadata)`.
    fn validate_discriminator_map(class_metadata: &ClassMetadata) -> Result<()> {
        let Some(mapping) = class_metadata.get_class_discriminator_mapping() else {
            return Ok(());
        };
        if mapping.get_types_mapping().is_empty() {
            return Err(Error::mapping(format!(
                "Discriminator map for \"{}\" cannot be empty.",
                class_metadata.get_name()
            )));
        }
        if let Some(default_type) = mapping.get_default_type()
            && mapping.get_class_for_type(default_type).is_none()
        {
            return Err(Error::mapping(format!(
                "Default type \"{default_type}\" for discriminator map of \"{}\" must be present in mapping types.",
                class_metadata.get_name()
            )));
        }
        Ok(())
    }

    /// `addDiscriminatorMapType($type, $mappedClass, $classMetadata)`.
    fn add_discriminator_map_type(
        &self,
        ty: &str,
        mapped_class: &str,
        class_metadata: &mut ClassMetadata,
    ) -> Result<()> {
        let name = class_metadata.get_name().to_owned();
        let cannot = |why: &str| {
            Error::mapping(format!(
                "Class \"{mapped_class}\" cannot add discriminator map type \"{ty}\" for \"{name}\" because {why}."
            ))
        };
        if !php::is_a(mapped_class, &name) {
            return Err(cannot("it is not a subtype of it"));
        }

        if let Some(types) = self
            .deferred
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_mut(&metadata_id(class_metadata))
        {
            // wait for the whole loader chain to run, so that types are added to the
            // final discriminator map, no matter which loader declares it
            types.push((ty.to_owned(), mapped_class.to_owned()));
            return Ok(());
        }

        let Some(mapping) = class_metadata.get_class_discriminator_mapping() else {
            return Err(cannot("the target does not declare a discriminator map"));
        };
        let mut types_mapping = mapping.get_types_mapping().to_vec();
        match types_mapping.iter().find(|(t, _)| t == ty) {
            Some((_, class)) if class != mapped_class => {
                return Err(Error::mapping(format!(
                    "Discriminator map type \"{ty}\" for \"{name}\" is already mapped to \"{class}\"."
                )));
            }
            Some(_) => {}
            None => types_mapping.push((ty.to_owned(), mapped_class.to_owned())),
        }
        let mapping = ClassDiscriminatorMapping::new(
            mapping.get_type_property(),
            types_mapping,
            mapping.get_default_type().map(str::to_owned),
        );
        class_metadata.set_class_discriminator_mapping(Some(mapping));
        Ok(())
    }

    /// `checkDiscriminatorMapTypeIsRegistered($attribute, $className)`.
    fn check_discriminator_map_type_is_registered(
        &self,
        attribute: &attribute::DiscriminatorMapType,
        class_name: &str,
    ) -> Result<()> {
        if self.discriminator_map_types.is_some()
            && !self
                .discriminator_map_types_of(&attribute.class)
                .iter()
                .any(|(ty, class)| *ty == attribute.r#type && class == class_name)
        {
            return Err(Error::mapping(format!(
                "Class \"{class_name}\" cannot add discriminator map type \"{}\" for \"{}\" because it is not registered with the loader. Make sure the class is in a path scanned for services and not in an excluded one, or register it with the \"discriminatorMapTypes\" argument of the loader.",
                attribute.r#type, attribute.class
            )));
        }
        Ok(())
    }

    fn source_classes(&self, class_name: &str) -> Vec<String> {
        let mut mapped = self
            .mapped_classes
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some((_, sources)) = mapped.iter().find(|(c, _)| c == class_name) {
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

    /// `loadAttributes($reflector)`: the component's attributes among
    /// `attributes`, instantiated.
    ///
    /// PHP yields the attributes one by one: an attribute that cannot be
    /// instantiated fails only when the loop reaches it, so each one is
    /// its own result.
    fn load_attributes(
        attributes: &[Attribute],
        on: &Reflector<'_>,
    ) -> Vec<Result<SerializerAttribute>> {
        let mut loaded = Vec::new();
        for attribute in attributes {
            let Some(instance) = SerializerAttribute::new_instance(attribute) else {
                continue;
            };
            // `ReflectionAttribute::newInstance()` refuses an attribute
            // that is repeated without `Attribute::IS_REPEATABLE`.
            let repeated = is_component_attribute(&attribute.name)
                && !REPEATABLE
                    .iter()
                    .any(|name| attribute.name.eq_ignore_ascii_case(name))
                && attributes
                    .iter()
                    .filter(|other| other.name.eq_ignore_ascii_case(&attribute.name))
                    .count()
                    > 1;
            let instance = if repeated {
                Err(Error::php(Thrown::new(
                    "Error",
                    format!("Attribute \"{}\" must not be repeated", attribute.name),
                    0,
                )))
            } else {
                instance
            };
            match instance {
                Ok(instance) => loaded.push(Ok(instance)),
                Err(error) => {
                    let Class::Php(thrown) = &error.class else {
                        loaded.push(Err(error));
                        break;
                    };
                    if thrown.class != "Error" {
                        loaded.push(Err(error));
                        break;
                    }
                    let on = match on {
                        Reflector::Class(class) => format!(" on class {class}"),
                        Reflector::Method(class, method) => format!(" on \"{class}::{method}()\""),
                        Reflector::Property(class, property) => {
                            format!(" on \"{class}::${property}\"")
                        }
                    };
                    loaded.push(Err(Error::mapping(format!(
                        "Could not instantiate attribute \"{}\"{on}.",
                        attribute.name
                    ))
                    .with_previous(error)));
                    break;
                }
            }
        }
        loaded
    }

    fn set_attribute_contexts_for_groups(
        attribute: &attribute::Context,
        metadata: &mut AttributeMetadata,
    ) {
        let context = &attribute.context;
        let groups = &attribute.groups;
        if !attribute.normalization_context.is_empty() || !context.is_empty() {
            let chosen = if attribute.normalization_context.is_empty() {
                context
            } else {
                &attribute.normalization_context
            };
            metadata.set_normalization_context_for_groups(chosen, groups);
        }
        if !attribute.denormalization_context.is_empty() || !context.is_empty() {
            let chosen = if attribute.denormalization_context.is_empty() {
                context
            } else {
                &attribute.denormalization_context
            };
            metadata.set_denormalization_context_for_groups(chosen, groups);
        }
    }

    /// The attribute metadata named `name`, added when missing.
    fn attribute_metadata<'m>(
        class_metadata: &'m mut ClassMetadata,
        name: &str,
    ) -> &'m mut AttributeMetadata {
        if class_metadata.attribute(name).is_none() {
            class_metadata.add_attribute_metadata(AttributeMetadata::new(name));
        }
        class_metadata
            .attribute_mut(name)
            .unwrap_or_else(|| unreachable!("the attribute was just added"))
    }

    #[expect(clippy::too_many_lines, reason = "upstream's method")]
    fn do_load_class_metadata(
        &self,
        reflection_class: &ClassInfo,
        class_metadata: &mut ClassMetadata,
    ) -> Result<bool> {
        let class_name = reflection_class.name.as_str();
        let declared = declared::get(class_name);
        let mut loaded = false;
        let mut class_groups: Vec<String> = Vec::new();
        let mut class_context_attributes = Vec::new();
        for attribute in Self::load_attributes(&declared.class, &Reflector::Class(class_name)) {
            let attribute = attribute?;
            loaded = true;
            match attribute {
                SerializerAttribute::DiscriminatorMap(map) => {
                    class_metadata.set_class_discriminator_mapping(Some(
                        ClassDiscriminatorMapping::new(
                            &map.type_property,
                            map.mapping,
                            map.default_type,
                        ),
                    ));
                }
                SerializerAttribute::DiscriminatorMapType(ty) => {
                    self.check_discriminator_map_type_is_registered(&ty, class_name)?;
                }
                SerializerAttribute::Groups(groups) => class_groups = groups.groups,
                SerializerAttribute::Context(context) => class_context_attributes.push(context),
                _ => {}
            }
        }

        for property in &reflection_class.properties {
            let metadata = Self::attribute_metadata(class_metadata, &property.name);
            if property.class != class_name {
                continue;
            }
            for context in &class_context_attributes {
                Self::set_attribute_contexts_for_groups(context, metadata);
            }
            for group in &class_groups {
                metadata.add_group(group);
            }
            for attribute in Self::load_attributes(
                declared.property(&property.name),
                &Reflector::Property(class_name, &property.name),
            ) {
                let attribute = attribute?;
                loaded = true;
                match attribute {
                    SerializerAttribute::Groups(groups) => {
                        for group in &groups.groups {
                            metadata.add_group(group);
                        }
                    }
                    SerializerAttribute::MaxDepth(depth) => {
                        metadata.set_max_depth(Some(depth.max_depth));
                    }
                    SerializerAttribute::SerializedName(name) => {
                        metadata.set_serialized_name_for_groups(
                            Some(name.serialized_name),
                            &name.groups,
                        );
                    }
                    SerializerAttribute::SerializedPath(path) => {
                        metadata.set_serialized_path_for_groups(
                            Some(path.serialized_path),
                            &path.groups,
                        );
                    }
                    SerializerAttribute::Ignore => metadata.set_ignore(true),
                    SerializerAttribute::Context(context) => {
                        Self::set_attribute_contexts_for_groups(&context, metadata);
                    }
                    _ => {}
                }
            }
        }

        for method in &reflection_class.methods {
            if method.class != class_name {
                continue;
            }
            let name = method.name.as_str();
            if name.len() >= 3
                && name[..3].eq_ignore_ascii_case("get")
                && required_parameters(method) > 0
            {
                continue; /*  matches the BC behavior in `Symfony\Component\Serializer\Normalizer\ObjectNormalizer::extractAttributes` */
            }
            let mut attribute_name =
                get_attribute_name_from_accessor(reflection_class, method, true);
            let accessor_or_mutator = attribute_name.is_some();
            let has_property =
                has_property_for_accessor(&declaring_class(reflection_class, method), name);
            let has_metadata = has_property || accessor_or_mutator;
            if has_metadata {
                let collides = |attribute_name: &str| {
                    !name.starts_with('s')
                        && has_property
                        && has_attribute_name_collision(reflection_class, attribute_name, name)
                };
                if attribute_name.as_deref().is_none_or(collides) {
                    attribute_name = Some(name.to_owned());
                }
            }
            let attribute_name = attribute_name.unwrap_or_default();
            if has_metadata {
                Self::attribute_metadata(class_metadata, &attribute_name);
            }
            let attributes =
                Self::load_attributes(declared.method(name), &Reflector::Method(class_name, name));
            let missing = |kind: &str| {
                Error::mapping(format!(
                    "{kind} on \"{class_name}::{name}()\" cannot be added. {kind} can only be added on methods beginning with \"get\", \"is\", \"has\", \"can\" or \"set\"."
                ))
            };
            for attribute in attributes {
                match attribute? {
                    SerializerAttribute::Groups(groups) => {
                        if !has_metadata {
                            return Err(missing("Groups"));
                        }
                        let metadata = Self::attribute_metadata(class_metadata, &attribute_name);
                        for group in &groups.groups {
                            metadata.add_group(group);
                        }
                    }
                    SerializerAttribute::MaxDepth(depth) => {
                        if !has_metadata {
                            return Err(missing("MaxDepth"));
                        }
                        Self::attribute_metadata(class_metadata, &attribute_name)
                            .set_max_depth(Some(depth.max_depth));
                    }
                    SerializerAttribute::SerializedName(serialized) => {
                        if !has_metadata {
                            return Err(missing("SerializedName"));
                        }
                        Self::attribute_metadata(class_metadata, &attribute_name)
                            .set_serialized_name_for_groups(
                                Some(serialized.serialized_name),
                                &serialized.groups,
                            );
                    }
                    SerializerAttribute::SerializedPath(path) => {
                        if !has_metadata {
                            return Err(missing("SerializedPath"));
                        }
                        Self::attribute_metadata(class_metadata, &attribute_name)
                            .set_serialized_path_for_groups(
                                Some(path.serialized_path),
                                &path.groups,
                            );
                    }
                    SerializerAttribute::Ignore => {
                        if has_metadata
                            && !has_public_property_for_accessor(reflection_class, &attribute_name)
                        {
                            Self::attribute_metadata(class_metadata, &attribute_name)
                                .set_ignore(true);
                        }
                    }
                    SerializerAttribute::Context(context) => {
                        if !has_metadata {
                            return Err(missing("Context"));
                        }
                        let metadata = Self::attribute_metadata(class_metadata, &attribute_name);
                        Self::set_attribute_contexts_for_groups(&context, metadata);
                    }
                    _ => {}
                }
                loaded = true;
            }
        }
        Ok(loaded)
    }
}

impl LoaderChainAwareInterface for AttributeLoader {
    fn prepare_loading(&self, metadata: &ClassMetadata) {
        self.deferred
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(metadata_id(metadata), Vec::new());
    }

    fn cancel_loading(&self, metadata: &ClassMetadata) {
        self.deferred
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&metadata_id(metadata));
    }

    fn finalize_loading(&self, metadata: &mut ClassMetadata) -> Result<()> {
        let deferred = self
            .deferred
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&metadata_id(metadata))
            .unwrap_or_default();
        for (ty, mapped_class) in &deferred {
            self.add_discriminator_map_type(ty, mapped_class, metadata)?;
        }
        Self::validate_discriminator_map(metadata)
    }
}

impl LoaderInterface for AttributeLoader {
    fn as_chain_aware(&self) -> Option<&dyn LoaderChainAwareInterface> {
        Some(self)
    }

    fn mapped_classes(&self) -> Option<Result<Vec<String>>> {
        Some(Ok(self.get_mapped_classes()))
    }

    fn load_class_metadata(&self, class_metadata: &mut ClassMetadata) -> Result<bool> {
        let class_name = class_metadata.get_name().to_owned();
        let mut source_classes = self.source_classes(&class_name);
        let discriminator_map_types = self.discriminator_map_types_of(&class_name);
        if source_classes.is_empty() && discriminator_map_types.is_empty() {
            return Ok(false);
        }
        // When a class is the target of #[ExtendsSerializationFor], its mapping only lists the
        // extension classes. The target's own attributes must still be loaded and merged,
        // so make sure the class is always part of its own source classes.
        if !source_classes.contains(&class_name) {
            source_classes.insert(0, class_name.clone());
        }
        let mut success = false;
        for source_class in &source_classes {
            let reflection_class = if *source_class == class_name {
                class_metadata.get_reflection_class()
            } else {
                php::class_info(source_class)
            };
            let Some(reflection_class) = reflection_class else {
                return Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
                    "ReflectionException",
                    format!("Class \"{source_class}\" does not exist"),
                    -1,
                )));
            };
            success = self.do_load_class_metadata(&reflection_class, class_metadata)? || success;
        }

        for (ty, mapped_class) in discriminator_map_types {
            self.add_discriminator_map_type(ty, mapped_class, class_metadata)?;
        }

        let deferred = self
            .deferred
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(&metadata_id(class_metadata));
        if !deferred {
            Self::validate_discriminator_map(class_metadata)?;
        }
        Ok(success)
    }
}
