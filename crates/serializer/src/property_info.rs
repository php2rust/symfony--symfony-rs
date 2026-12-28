//! Port of Symfony\Component\PropertyInfo\Extractor\SerializerExtractor.php:
//! lists the properties of a class using the serializer's class metadata,
//! filtered by the `serializer_groups` context key.
//!
//! It lives in this crate because symfony-serializer depends on
//! symfony-property-info (PHP has no such direction between the two).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info Extractor/SerializerExtractor.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_property_info::{Context, PropertyListExtractor};
use symfony_type_info::Exception;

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

/// `array_intersect($names, $groups)` is not empty: the groups compare as
/// strings.
fn intersects<S: AsRef<str>>(names: &[S], groups: &[Value]) -> bool {
    names.iter().any(|name| {
        groups.iter().any(|group| {
            group
                .to_php_string()
                .is_some_and(|group| group.as_bytes() == name.as_ref().as_bytes())
        })
    })
}

impl PropertyListExtractor for SerializerExtractor {
    fn get_properties(
        &self,
        class: &str,
        context: &Context,
    ) -> Result<Option<Vec<String>>, Exception> {
        // Not set, or neither null nor an array: no answer.
        let serializer_groups = match &context.serializer_groups {
            Some(Value::Null) => None,
            Some(Value::Array(groups)) => Some(groups.values().cloned().collect::<Vec<_>>()),
            _ => return Ok(None),
        };

        if !self
            .class_metadata_factory
            .has_metadata_for(ClassOrObject::Class(class))
        {
            return Ok(None);
        }

        let enable_default_groups = context.enable_default_groups.unwrap_or(false);

        let groups_has_been_defined = if enable_default_groups {
            serializer_groups
                .as_ref()
                .is_some_and(|groups| !groups.is_empty())
        } else {
            serializer_groups.is_some()
        };
        let mut groups = serializer_groups.unwrap_or_default();
        let default_groups = [
            "Default",
            class
                .rsplit_once('\\')
                .map_or(class, |(_, short_name)| short_name),
        ];

        if enable_default_groups && intersects(&default_groups, &groups) {
            groups.extend(default_groups.map(Value::from));
        }
        // in_array('*', $groups, true)
        let any_group = !groups_has_been_defined
            || groups
                .iter()
                .any(|g| matches!(g, Value::String(s) if s.as_bytes() == b"*"));

        let serializer_class_metadata = self
            .class_metadata_factory
            .get_metadata_for(ClassOrObject::Class(class))
            .map_err(|e| Exception::Thrown(e.to_thrown()))?;

        let mut properties = Vec::new();
        for serializer_attribute_metadata in serializer_class_metadata.get_attributes_metadata() {
            if serializer_attribute_metadata.is_ignored() {
                continue;
            }

            let attribute_groups = serializer_attribute_metadata.get_groups();
            let in_groups = any_group
                || if attribute_groups.is_empty() && enable_default_groups {
                    intersects(&default_groups, &groups)
                } else {
                    intersects(attribute_groups, &groups)
                };
            if in_groups {
                properties.push(serializer_attribute_metadata.get_name().to_owned());
            }
        }

        Ok(Some(properties))
    }
}
