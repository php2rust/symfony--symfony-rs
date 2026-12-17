//! Port of Symfony\Component\PropertyInfo\Extractor\SerializerExtractor.php:
//! lists the properties of a class using the serializer's class metadata,
//! filtered by the `serializer_groups` context key.
//!
//! It lives in this crate because symfony-serializer depends on
//! symfony-property-info (PHP has no such direction between the two).
//! A class whose metadata the factory cannot load gives `None` (PHP
//! would let the factory's exception through; the extractor interface
//! here has no error).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info Extractor/SerializerExtractor.php

use std::sync::Arc;

use php_value::Value;
use symfony_property_info::{Context, PropertyListExtractor};

use crate::ClassOrObject;
use crate::mapping::factory::ClassMetadataFactoryInterface;

/// `SerializerExtractor` (`final`).
pub struct SerializerExtractor {
    class_metadata_factory: Arc<dyn ClassMetadataFactoryInterface>,
}

impl std::fmt::Debug for SerializerExtractor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SerializerExtractor")
            .finish_non_exhaustive()
    }
}

impl SerializerExtractor {
    /// `SerializerExtractor::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\PropertyInfo\\Extractor\\SerializerExtractor";

    /// `new SerializerExtractor($classMetadataFactory)`.
    pub fn new(class_metadata_factory: Arc<dyn ClassMetadataFactoryInterface>) -> Self {
        Self {
            class_metadata_factory,
        }
    }
}

/// The strings of `groups` (`$context['serializer_groups']`, an array).
fn group_strings(groups: &php_value::PhpArray) -> Vec<Value> {
    groups.iter().map(|(_, group)| group.clone()).collect()
}

impl PropertyListExtractor for SerializerExtractor {
    fn get_properties(&self, class: &str, context: &Context) -> Option<Vec<String>> {
        // Not set, or neither null nor an array: no answer.
        let groups = match context.serializer_groups.as_ref()? {
            Value::Null => None,
            Value::Array(groups) => Some(group_strings(groups)),
            _ => return None,
        };

        if !self
            .class_metadata_factory
            .has_metadata_for(ClassOrObject::Class(class))
        {
            return None;
        }

        let serializer_class_metadata = self
            .class_metadata_factory
            .get_metadata_for(ClassOrObject::Class(class))
            .ok()?;

        let mut properties = Vec::new();
        for serializer_attribute_metadata in serializer_class_metadata.get_attributes_metadata() {
            if serializer_attribute_metadata.is_ignored() {
                continue;
            }
            let in_groups = match &groups {
                None => true,
                Some(groups) => {
                    // in_array('*', $groups, true)
                    groups.iter().any(|g| matches!(g, Value::String(s) if s.as_bytes() == b"*"))
                        // array_intersect($metadata->getGroups(), $groups):
                        // compares as strings.
                        || serializer_attribute_metadata.get_groups().iter().any(|group| {
                            groups.iter().any(|g| {
                                g.to_php_string().is_some_and(|g| g.as_bytes() == group.as_bytes())
                            })
                        })
                }
            };
            if in_groups {
                properties.push(serializer_attribute_metadata.get_name().to_owned());
            }
        }

        Some(properties)
    }
}
