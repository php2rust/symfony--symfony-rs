//! Port of symfony/json-streamer Mapping/PropertyMetadataLoaderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Mapping/PropertyMetadataLoaderInterface.php

use php2rs_compatibility_tools::value::{Key, PhpArray};
use symfony_type_info::Type;

use crate::Result;
use crate::mapping::PropertyMetadata;

/// `array<string, PropertyMetadata>`: the metadata by streamed name, in
/// order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata(pub Vec<(Key, PropertyMetadata)>);

impl Metadata {
    /// The streamed names (`array_keys()`).
    pub fn keys(&self) -> Vec<Key> {
        self.0.iter().map(|(k, _)| k.clone()).collect()
    }

    /// `$metadata[$name]`.
    pub fn get(&self, name: impl Into<Key>) -> Option<&PropertyMetadata> {
        let key = name.into();
        self.0.iter().find(|(k, _)| *k == key).map(|(_, m)| m)
    }

    /// `$result[$streamedName] = $metadata`: replaced in place, or
    /// added last.
    pub fn set(&mut self, name: impl Into<Key>, metadata: PropertyMetadata) {
        let key = name.into();
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = metadata,
            None => self.0.push((key, metadata)),
        }
    }

    /// The pairs, in order.
    pub fn iter(&self) -> impl Iterator<Item = &(Key, PropertyMetadata)> {
        self.0.iter()
    }

    /// The number of properties.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there is no property.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl IntoIterator for Metadata {
    type Item = (Key, PropertyMetadata);
    type IntoIter = std::vec::IntoIter<(Key, PropertyMetadata)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// The `$context` the generators give a loader: the type they generate
/// for (`original_type`, or the generic type of the class being loaded),
/// and the generators' own entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    /// `$context['original_type']`.
    pub original_type: Type,
    /// `$context['generated_classes']`: the object types (as strings)
    /// already made, in order.
    pub generated_classes: Vec<(String, bool)>,
    /// `$context['depth']` (the stream writer generator's).
    pub depth: Option<i64>,
    /// `$context['generic_depths']`: by class name.
    pub generic_depths: Vec<(String, i64)>,
}

impl Context {
    /// `['original_type' => $type]`.
    pub const fn new(original_type: Type) -> Self {
        Self {
            original_type,
            generated_classes: Vec::new(),
            depth: None,
            generic_depths: Vec::new(),
        }
    }
}

/// `PropertyMetadataLoaderInterface`: the metadata of a class's
/// properties.
pub trait PropertyMetadataLoaderInterface: Send + Sync {
    /// `load($className, $options, $context)`.
    ///
    /// # Errors
    ///
    /// The loader's exceptions.
    fn load(&self, class_name: &str, options: &PhpArray, context: &Context) -> Result<Metadata>;
}
