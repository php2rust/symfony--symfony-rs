//! Port of Symfony\Component\Serializer\Mapping\AttributeMetadata.php and
//! ClassMetadata.php: what the loaders know about a class's attributes
//! (groups, serialized names and paths, max depth, ignore, contexts) and
//! its discriminator map.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/AttributeMetadata.php Mapping/AttributeMetadataInterface.php Mapping/ClassMetadata.php Mapping/ClassMetadataInterface.php

mod class_discriminator;
pub mod factory;
pub mod loader;
pub mod serialization;

pub use class_discriminator::{
    ClassDiscriminatorFromClassMetadata, ClassDiscriminatorMapping,
    ClassDiscriminatorResolverInterface,
};
use php_value::reflection::ClassInfo;
use php_value::{Key, PhpArray, Value};
use symfony_property_access::PropertyPath;

use crate::php::ArrayExt;

/// `AttributeMetadata`: the metadata of one attribute (a property, or
/// what an accessor or mutator stands for).
#[derive(Debug, Clone, PartialEq)]
pub struct AttributeMetadata {
    name: String,
    groups: Vec<String>,
    max_depth: Option<i64>,
    serialized_name: Option<String>,
    serialized_path: Option<PropertyPath>,
    ignore: bool,
    normalization_contexts: PhpArray,
    denormalization_contexts: PhpArray,
}

/// `array_merge($contexts['*'] ?? [], ...$contexts[$group] for $groups)`.
fn context_for_groups(contexts: &PhpArray, groups: &[String]) -> PhpArray {
    let mut merged = match contexts.get_str("*") {
        Some(Value::Array(all)) => array_merge(&PhpArray::new(), all),
        _ => PhpArray::new(),
    };
    for group in groups {
        if let Some(Value::Array(context)) = contexts.get(&Key::from(group.as_str())) {
            merged = array_merge(&merged, context);
        }
    }
    merged
}

/// `array_merge($a, $b)`.
pub(crate) fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut result = PhpArray::new();
    for array in [a, b] {
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    // An array has fewer than `i64::MAX` elements.
                    let _ = result.push(value.clone());
                }
                Key::Str(_) => result.insert(key.clone(), value.clone()),
            }
        }
    }
    result
}

fn set_for_groups(contexts: &mut PhpArray, context: &PhpArray, groups: &[String]) {
    if groups.is_empty() {
        contexts.insert("*", Value::Array(context.clone()));
    }
    for group in groups {
        contexts.insert(group.as_str(), Value::Array(context.clone()));
    }
}

impl AttributeMetadata {
    /// `new AttributeMetadata($name)`.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            groups: Vec::new(),
            max_depth: None,
            serialized_name: None,
            serialized_path: None,
            ignore: false,
            normalization_contexts: PhpArray::new(),
            denormalization_contexts: PhpArray::new(),
        }
    }

    /// `getName()`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `addGroup($group)`.
    pub fn add_group(&mut self, group: &str) {
        if !self.groups.iter().any(|g| g == group) {
            self.groups.push(group.to_owned());
        }
    }

    /// `getGroups()`.
    pub fn get_groups(&self) -> &[String] {
        &self.groups
    }

    /// `setMaxDepth($maxDepth)`.
    pub const fn set_max_depth(&mut self, max_depth: Option<i64>) {
        self.max_depth = max_depth;
    }

    /// `getMaxDepth()`.
    pub const fn get_max_depth(&self) -> Option<i64> {
        self.max_depth
    }

    /// `setSerializedName($serializedName)`.
    pub fn set_serialized_name(&mut self, serialized_name: Option<String>) {
        self.serialized_name = serialized_name;
    }

    /// `getSerializedName()`.
    pub fn get_serialized_name(&self) -> Option<&str> {
        self.serialized_name.as_deref()
    }

    /// `setSerializedPath($serializedPath)`.
    pub fn set_serialized_path(&mut self, serialized_path: Option<PropertyPath>) {
        self.serialized_path = serialized_path;
    }

    /// `getSerializedPath()`.
    pub const fn get_serialized_path(&self) -> Option<&PropertyPath> {
        self.serialized_path.as_ref()
    }

    /// `setIgnore($ignore)`.
    pub const fn set_ignore(&mut self, ignore: bool) {
        self.ignore = ignore;
    }

    /// `isIgnored()`.
    pub const fn is_ignored(&self) -> bool {
        self.ignore
    }

    /// `getNormalizationContexts()`: group (or `*`) => context.
    pub const fn get_normalization_contexts(&self) -> &PhpArray {
        &self.normalization_contexts
    }

    /// `getNormalizationContextForGroups($groups)`.
    pub fn get_normalization_context_for_groups(&self, groups: &[String]) -> PhpArray {
        context_for_groups(&self.normalization_contexts, groups)
    }

    /// `setNormalizationContextForGroups($context, $groups)`.
    pub fn set_normalization_context_for_groups(&mut self, context: &PhpArray, groups: &[String]) {
        set_for_groups(&mut self.normalization_contexts, context, groups);
    }

    /// `getDenormalizationContexts()`: group (or `*`) => context.
    pub const fn get_denormalization_contexts(&self) -> &PhpArray {
        &self.denormalization_contexts
    }

    /// `getDenormalizationContextForGroups($groups)`.
    pub fn get_denormalization_context_for_groups(&self, groups: &[String]) -> PhpArray {
        context_for_groups(&self.denormalization_contexts, groups)
    }

    /// `setDenormalizationContextForGroups($context, $groups)`.
    pub fn set_denormalization_context_for_groups(
        &mut self,
        context: &PhpArray,
        groups: &[String],
    ) {
        set_for_groups(&mut self.denormalization_contexts, context, groups);
    }

    /// `merge($attributeMetadata)`.
    pub fn merge(&mut self, other: &Self) {
        for group in &other.groups {
            self.add_group(group);
        }
        // Overwrite only if not defined
        if self.max_depth.is_none() {
            self.max_depth = other.max_depth;
        }
        if self.serialized_name.is_none() {
            self.serialized_name.clone_from(&other.serialized_name);
        }
        if self.serialized_path.is_none() {
            self.serialized_path.clone_from(&other.serialized_path);
        }
        // Overwrite only if both contexts are empty
        if self.normalization_contexts.is_empty() && self.denormalization_contexts.is_empty() {
            self.normalization_contexts = other.normalization_contexts.clone();
            self.denormalization_contexts = other.denormalization_contexts.clone();
        }
        if other.ignore {
            self.ignore = true;
        }
    }
}

/// `ClassMetadata`: the attributes of a class, by name in the order they
/// were added, and its discriminator map.
#[derive(Debug, Clone)]
pub struct ClassMetadata {
    name: String,
    attributes_metadata: Vec<AttributeMetadata>,
    class_discriminator_mapping: Option<ClassDiscriminatorMapping>,
    /// `getReflectionClass()`, when the class's description came with an
    /// object rather than from the class table.
    reflection_class: Option<ClassInfo>,
}

/// `assertEquals()` compares what the metadata says, not the reflection
/// object PHP creates lazily.
impl PartialEq for ClassMetadata {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.attributes_metadata == other.attributes_metadata
            && self.class_discriminator_mapping == other.class_discriminator_mapping
    }
}

impl ClassMetadata {
    /// `new ClassMetadata($class, $classDiscriminatorMapping)`.
    pub fn new(class: &str, mapping: Option<ClassDiscriminatorMapping>) -> Self {
        Self {
            name: class.to_owned(),
            attributes_metadata: Vec::new(),
            class_discriminator_mapping: mapping,
            reflection_class: None,
        }
    }

    /// The metadata of a class whose description `info` is known (an
    /// object's class, which may not be in the class table).
    #[must_use]
    pub fn with_reflection_class(mut self, info: ClassInfo) -> Self {
        self.reflection_class = Some(info);
        self
    }

    /// `getReflectionClass()`: the class's description, `None` for a class
    /// that is not declared.
    pub fn get_reflection_class(&self) -> Option<ClassInfo> {
        self.reflection_class
            .clone()
            .or_else(|| crate::php::class_info(&self.name))
    }

    /// `getName()`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `addAttributeMetadata($attributeMetadata)`: replaces the attribute
    /// of the same name in its place.
    pub fn add_attribute_metadata(&mut self, metadata: AttributeMetadata) {
        if let Some(existing) = self
            .attributes_metadata
            .iter_mut()
            .find(|m| m.name == metadata.name)
        {
            *existing = metadata;
        } else {
            self.attributes_metadata.push(metadata);
        }
    }

    /// `getAttributesMetadata()`, in order.
    pub fn get_attributes_metadata(&self) -> &[AttributeMetadata] {
        &self.attributes_metadata
    }

    /// `getAttributesMetadata()[$name] ?? null`.
    pub fn attribute(&self, name: &str) -> Option<&AttributeMetadata> {
        self.attributes_metadata.iter().find(|m| m.name == name)
    }

    /// `getAttributesMetadata()[$name]`, to change it.
    pub fn attribute_mut(&mut self, name: &str) -> Option<&mut AttributeMetadata> {
        self.attributes_metadata.iter_mut().find(|m| m.name == name)
    }

    /// `merge($classMetadata)`.
    pub fn merge(&mut self, other: &Self) {
        for metadata in &other.attributes_metadata {
            match self.attribute_mut(&metadata.name) {
                Some(existing) => existing.merge(metadata),
                None => self.attributes_metadata.push(metadata.clone()),
            }
        }
    }

    /// `getClassDiscriminatorMapping()`.
    pub const fn get_class_discriminator_mapping(&self) -> Option<&ClassDiscriminatorMapping> {
        self.class_discriminator_mapping.as_ref()
    }

    /// `setClassDiscriminatorMapping($mapping)`.
    pub fn set_class_discriminator_mapping(&mut self, mapping: Option<ClassDiscriminatorMapping>) {
        self.class_discriminator_mapping = mapping;
    }
}

/// `AttributeMetadataInterface`: what an attribute's metadata gives.
/// [`AttributeMetadata`] is its one implementation.
pub trait AttributeMetadataInterface {
    /// `getName()`.
    fn get_name(&self) -> &str;
    /// `addGroup($group)`.
    fn add_group(&mut self, group: &str);
    /// `getGroups()`.
    fn get_groups(&self) -> &[String];
    /// `setMaxDepth($maxDepth)`.
    fn set_max_depth(&mut self, max_depth: Option<i64>);
    /// `getMaxDepth()`.
    fn get_max_depth(&self) -> Option<i64>;
    /// `setSerializedName($serializedName)`.
    fn set_serialized_name(&mut self, serialized_name: Option<String>);
    /// `getSerializedName()`.
    fn get_serialized_name(&self) -> Option<&str>;
    /// `setSerializedPath($serializedPath)`.
    fn set_serialized_path(&mut self, serialized_path: Option<PropertyPath>);
    /// `getSerializedPath()`.
    fn get_serialized_path(&self) -> Option<&PropertyPath>;
    /// `setIgnore($ignore)`.
    fn set_ignore(&mut self, ignore: bool);
    /// `isIgnored()`.
    fn is_ignored(&self) -> bool;
    /// `merge($attributeMetadata)`.
    fn merge(&mut self, other: &Self)
    where
        Self: Sized;
    /// `getNormalizationContexts()`.
    fn get_normalization_contexts(&self) -> &PhpArray;
    /// `getNormalizationContextForGroups($groups)`.
    fn get_normalization_context_for_groups(&self, groups: &[String]) -> PhpArray;
    /// `setNormalizationContextForGroups($context, $groups)`.
    fn set_normalization_context_for_groups(&mut self, context: &PhpArray, groups: &[String]);
    /// `getDenormalizationContexts()`.
    fn get_denormalization_contexts(&self) -> &PhpArray;
    /// `getDenormalizationContextForGroups($groups)`.
    fn get_denormalization_context_for_groups(&self, groups: &[String]) -> PhpArray;
    /// `setDenormalizationContextForGroups($context, $groups)`.
    fn set_denormalization_context_for_groups(&mut self, context: &PhpArray, groups: &[String]);
}

impl AttributeMetadataInterface for AttributeMetadata {
    fn get_name(&self) -> &str {
        Self::get_name(self)
    }

    fn add_group(&mut self, group: &str) {
        Self::add_group(self, group);
    }

    fn get_groups(&self) -> &[String] {
        Self::get_groups(self)
    }

    fn set_max_depth(&mut self, max_depth: Option<i64>) {
        Self::set_max_depth(self, max_depth);
    }

    fn get_max_depth(&self) -> Option<i64> {
        Self::get_max_depth(self)
    }

    fn set_serialized_name(&mut self, serialized_name: Option<String>) {
        Self::set_serialized_name(self, serialized_name);
    }

    fn get_serialized_name(&self) -> Option<&str> {
        Self::get_serialized_name(self)
    }

    fn set_serialized_path(&mut self, serialized_path: Option<PropertyPath>) {
        Self::set_serialized_path(self, serialized_path);
    }

    fn get_serialized_path(&self) -> Option<&PropertyPath> {
        Self::get_serialized_path(self)
    }

    fn set_ignore(&mut self, ignore: bool) {
        Self::set_ignore(self, ignore);
    }

    fn is_ignored(&self) -> bool {
        Self::is_ignored(self)
    }

    fn merge(&mut self, other: &Self) {
        Self::merge(self, other);
    }

    fn get_normalization_contexts(&self) -> &PhpArray {
        Self::get_normalization_contexts(self)
    }

    fn get_normalization_context_for_groups(&self, groups: &[String]) -> PhpArray {
        Self::get_normalization_context_for_groups(self, groups)
    }

    fn set_normalization_context_for_groups(&mut self, context: &PhpArray, groups: &[String]) {
        Self::set_normalization_context_for_groups(self, context, groups);
    }

    fn get_denormalization_contexts(&self) -> &PhpArray {
        Self::get_denormalization_contexts(self)
    }

    fn get_denormalization_context_for_groups(&self, groups: &[String]) -> PhpArray {
        Self::get_denormalization_context_for_groups(self, groups)
    }

    fn set_denormalization_context_for_groups(&mut self, context: &PhpArray, groups: &[String]) {
        Self::set_denormalization_context_for_groups(self, context, groups);
    }
}

/// `ClassMetadataInterface`: what a class's metadata gives.
/// [`ClassMetadata`] is its one implementation.
pub trait ClassMetadataInterface {
    /// `getName()`.
    fn get_name(&self) -> &str;
    /// `addAttributeMetadata($attributeMetadata)`.
    fn add_attribute_metadata(&mut self, metadata: AttributeMetadata);
    /// `getAttributesMetadata()`.
    fn get_attributes_metadata(&self) -> &[AttributeMetadata];
    /// `merge($classMetadata)`.
    fn merge(&mut self, other: &Self)
    where
        Self: Sized;
    /// `getReflectionClass()`.
    fn get_reflection_class(&self) -> Option<ClassInfo>;
    /// `getClassDiscriminatorMapping()`.
    fn get_class_discriminator_mapping(&self) -> Option<&ClassDiscriminatorMapping>;
    /// `setClassDiscriminatorMapping($mapping)`.
    fn set_class_discriminator_mapping(&mut self, mapping: Option<ClassDiscriminatorMapping>);
}

impl ClassMetadataInterface for ClassMetadata {
    fn get_name(&self) -> &str {
        Self::get_name(self)
    }

    fn add_attribute_metadata(&mut self, metadata: AttributeMetadata) {
        Self::add_attribute_metadata(self, metadata);
    }

    fn get_attributes_metadata(&self) -> &[AttributeMetadata] {
        Self::get_attributes_metadata(self)
    }

    fn merge(&mut self, other: &Self) {
        Self::merge(self, other);
    }

    fn get_reflection_class(&self) -> Option<ClassInfo> {
        Self::get_reflection_class(self)
    }

    fn get_class_discriminator_mapping(&self) -> Option<&ClassDiscriminatorMapping> {
        Self::get_class_discriminator_mapping(self)
    }

    fn set_class_discriminator_mapping(&mut self, mapping: Option<ClassDiscriminatorMapping>) {
        Self::set_class_discriminator_mapping(self, mapping);
    }
}
