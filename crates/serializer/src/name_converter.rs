//! Port of Symfony\Component\Serializer\NameConverter\*.php: what turns a
//! property name into the key of the normalized data and back.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer NameConverter/NameConverterInterface.php NameConverter/CamelCaseToSnakeCaseNameConverter.php NameConverter/SnakeCaseToCamelCaseNameConverter.php NameConverter/MetadataAwareNameConverter.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock};

use php_value::Value;

use crate::exception::Error;
use crate::mapping::factory::ClassMetadataFactoryInterface;
use crate::mapping::loader::accessor_collision_resolver::lcfirst;
use crate::normalizer::abstract_normalizer::GROUPS;
use crate::php::ArrayExt;
use crate::{ClassOrObject, Context, Result};

/// `NameConverterInterface`.
pub trait NameConverterInterface: Send + Sync {
    /// `normalize($propertyName, $class, $format, $context)`.
    ///
    /// # Errors
    ///
    /// `LogicException` for conflicting mapping, and what the metadata
    /// factory throws.
    fn normalize(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String>;

    /// `denormalize($propertyName, $class, $format, $context)`.
    ///
    /// # Errors
    ///
    /// `UnexpectedPropertyException` and `LogicException`, and what the
    /// metadata factory throws.
    fn denormalize(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String>;
}

/// `strtolower(preg_replace('/[A-Z]/', '_\\0', lcfirst($name)))`.
fn snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for c in lcfirst(name).chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// `preg_replace_callback('/(^|_|\.)++(.)/', fn ($m) => ('.' === $m[1] ?
/// '_' : '').strtoupper($m[2]), $name)`: each run of separators (or the
/// start) and the character after it become that character upper-cased,
/// a run ending in `.` keeping one `_`.
fn camel_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len());
    let mut i = 0;
    let mut at_start = true;
    while i < chars.len() {
        let start = i;
        // `(^|_|\.)++`: possessive, so the run takes every separator; at
        // the start `^` matches first, empty, which ends the repetition.
        let mut last_separator = None;
        while !at_start && i < chars.len() && (chars[i] == '_' || chars[i] == '.') {
            last_separator = Some(chars[i]);
            i += 1;
        }
        let matched_prefix = at_start || last_separator.is_some();
        // The group must be followed by any character (`.` matches all
        // but a newline).
        if matched_prefix && i < chars.len() && chars[i] != '\n' {
            if last_separator == Some('.') {
                out.push('_');
            }
            out.extend(chars[i].to_uppercase());
            i += 1;
        } else {
            out.extend(&chars[start..i]);
            if i < chars.len() {
                out.push(chars[i]);
                i += 1;
            }
        }
        at_start = false;
    }
    out
}

/// `CamelCaseToSnakeCaseNameConverter`.
#[derive(Debug, Clone, Default)]
pub struct CamelCaseToSnakeCaseNameConverter {
    attributes: Option<Vec<String>>,
    lower_camel_case: bool,
}

/// `CamelCaseToSnakeCaseNameConverter::REQUIRE_SNAKE_CASE_PROPERTIES`.
pub const REQUIRE_SNAKE_CASE_PROPERTIES: &str = "require_snake_case_properties";
/// `SnakeCaseToCamelCaseNameConverter::REQUIRE_CAMEL_CASE_PROPERTIES`.
pub const REQUIRE_CAMEL_CASE_PROPERTIES: &str = "require_camel_case_properties";

impl CamelCaseToSnakeCaseNameConverter {
    /// `new CamelCaseToSnakeCaseNameConverter($attributes,
    /// $lowerCamelCase)`.
    pub const fn new(attributes: Option<Vec<String>>, lower_camel_case: bool) -> Self {
        Self {
            attributes,
            lower_camel_case,
        }
    }

    fn listed(&self, name: &str) -> bool {
        self.attributes
            .as_ref()
            .is_none_or(|attributes| attributes.iter().any(|a| a == name))
    }
}

impl NameConverterInterface for CamelCaseToSnakeCaseNameConverter {
    fn normalize(
        &self,
        property_name: &str,
        _class: Option<&str>,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<String> {
        if self.listed(property_name) {
            return Ok(snake_case(property_name));
        }
        Ok(property_name.to_owned())
    }

    fn denormalize(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        if context
            .get_str(REQUIRE_SNAKE_CASE_PROPERTIES)
            .is_some_and(Value::is_truthy)
            && property_name != self.normalize(property_name, class, format, context)?
        {
            return Err(Error::unexpected_property(property_name));
        }
        let mut camel_cased_name = camel_case(property_name);
        if self.lower_camel_case {
            camel_cased_name = lcfirst(&camel_cased_name);
        }
        if self.listed(&camel_cased_name) {
            return Ok(camel_cased_name);
        }
        Ok(property_name.to_owned())
    }
}

/// `SnakeCaseToCamelCaseNameConverter`.
#[derive(Debug, Clone, Default)]
pub struct SnakeCaseToCamelCaseNameConverter {
    attributes: Option<Vec<String>>,
    lower_camel_case: bool,
}

impl SnakeCaseToCamelCaseNameConverter {
    /// `new SnakeCaseToCamelCaseNameConverter($attributes,
    /// $lowerCamelCase)`.
    pub const fn new(attributes: Option<Vec<String>>, lower_camel_case: bool) -> Self {
        Self {
            attributes,
            lower_camel_case,
        }
    }
}

impl NameConverterInterface for SnakeCaseToCamelCaseNameConverter {
    fn normalize(
        &self,
        property_name: &str,
        _class: Option<&str>,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<String> {
        if let Some(attributes) = &self.attributes
            && !attributes.iter().any(|a| a == property_name)
        {
            return Ok(property_name.to_owned());
        }
        let mut camel_cased_name = camel_case(property_name);
        if self.lower_camel_case {
            camel_cased_name = lcfirst(&camel_cased_name);
        }
        Ok(camel_cased_name)
    }

    fn denormalize(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        if context
            .get_str(REQUIRE_CAMEL_CASE_PROPERTIES)
            .is_some_and(Value::is_truthy)
            && property_name != self.normalize(property_name, class, format, context)?
        {
            return Err(Error::unexpected_property(property_name));
        }
        let snake_cased = snake_case(property_name);
        if self
            .attributes
            .as_ref()
            .is_none_or(|attributes| attributes.contains(&snake_cased))
        {
            return Ok(snake_cased);
        }
        Ok(property_name.to_owned())
    }
}

/// Per class: attribute => serialized name, in order.
type NormalizeCacheEntry = Vec<(String, Option<String>)>;

/// `MetadataAwareNameConverter`: the serialized names of the class
/// metadata, else a fallback converter.
pub struct MetadataAwareNameConverter {
    metadata_factory: Arc<dyn ClassMetadataFactoryInterface>,
    fallback_name_converter: Option<Arc<dyn NameConverterInterface>>,
    normalize_cache: RwLock<HashMap<String, NormalizeCacheEntry>>,
    denormalize_cache: RwLock<HashMap<String, HashMap<String, String>>>,
    attributes_metadata_cache: RwLock<HashMap<String, HashMap<String, String>>>,
}

impl fmt::Debug for MetadataAwareNameConverter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MetadataAwareNameConverter")
            .finish_non_exhaustive()
    }
}

impl MetadataAwareNameConverter {
    /// How many classes `$denormalizeCache` holds.
    pub fn denormalize_cache_len(&self) -> usize {
        self.denormalize_cache
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// How many classes `$attributesMetadataCache` holds.
    pub fn attributes_metadata_cache_len(&self) -> usize {
        self.attributes_metadata_cache
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// How many property names `$normalizeCache[$class]` holds.
    pub fn normalize_cache_len(&self, class: &str) -> usize {
        self.normalize_cache
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(class)
            .map_or(0, Vec::len)
    }

    /// Whether `$normalizeCache` is `[]`.
    pub fn normalize_cache_is_empty(&self) -> bool {
        self.normalize_cache
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    }

    /// `array_sum(array_map('count', $denormalizeCache))`.
    pub fn denormalize_cache_entry_count(&self) -> usize {
        self.denormalize_cache
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .map(HashMap::len)
            .sum()
    }

    /// `new MetadataAwareNameConverter($metadataFactory,
    /// $fallbackNameConverter)`.
    pub fn new(
        metadata_factory: Arc<dyn ClassMetadataFactoryInterface>,
        fallback_name_converter: Option<Arc<dyn NameConverterInterface>>,
    ) -> Self {
        Self {
            metadata_factory,
            fallback_name_converter,
            normalize_cache: RwLock::new(HashMap::new()),
            denormalize_cache: RwLock::new(HashMap::new()),
            attributes_metadata_cache: RwLock::new(HashMap::new()),
        }
    }

    fn get_cache_value_for_normalization(
        &self,
        property_name: &str,
        class: &str,
    ) -> Result<Option<String>> {
        if !self
            .metadata_factory
            .has_metadata_for(ClassOrObject::Class(class))
        {
            return Ok(None);
        }
        let metadata = self
            .metadata_factory
            .get_metadata_for(ClassOrObject::Class(class))?;
        let Some(attribute) = metadata.attribute(property_name) else {
            return Ok(None);
        };
        if attribute.get_serialized_name().is_some() && attribute.get_serialized_path().is_some() {
            return Err(Error::logic(format!(
                "Found SerializedName and SerializedPath attributes on property \"{property_name}\" of class \"{class}\"."
            )));
        }
        Ok(attribute.get_serialized_name().map(str::to_owned))
    }

    fn normalize_fallback(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        self.fallback_name_converter.as_ref().map_or_else(
            || Ok(property_name.to_owned()),
            |fallback| fallback.normalize(property_name, class, format, context),
        )
    }

    fn denormalize_fallback(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        self.fallback_name_converter.as_ref().map_or_else(
            || Ok(property_name.to_owned()),
            |fallback| fallback.denormalize(property_name, class, format, context),
        )
    }

    fn get_cache_value_for_attributes_metadata(
        &self,
        class: &str,
        context: &Context,
    ) -> Result<HashMap<String, String>> {
        if !self
            .metadata_factory
            .has_metadata_for(ClassOrObject::Class(class))
        {
            return Ok(HashMap::new());
        }
        let metadata = self
            .metadata_factory
            .get_metadata_for(ClassOrObject::Class(class))?;
        let context_groups: Vec<String> = match context.get_str(GROUPS) {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(groups)) => groups
                .values()
                .filter_map(|g| g.to_php_string().map(|s| s.to_string_lossy().into_owned()))
                .collect(),
            Some(other) => other
                .to_php_string()
                .map_or_default(|s| vec![s.to_string_lossy().into_owned()]),
        };
        let mut cache = HashMap::new();
        for attribute in metadata.get_attributes_metadata() {
            let name = attribute.get_name();
            let Some(serialized_name) = attribute.get_serialized_name() else {
                continue;
            };
            if attribute.get_serialized_path().is_some() {
                return Err(Error::logic(format!(
                    "Found SerializedName and SerializedPath attributes on property \"{name}\" of class \"{class}\"."
                )));
            }
            let metadata_groups = attribute.get_groups();
            if context_groups.is_empty() {
                let same_name_metadata = metadata.attribute(serialized_name);
                // without groups to tell them apart, the attribute using that name for itself wins
                if !metadata_groups.is_empty()
                    && same_name_metadata.is_some_and(|m| m.get_serialized_name().is_none())
                {
                    continue;
                }
            } else if metadata_groups.is_empty()
                || (!metadata_groups.iter().any(|g| context_groups.contains(g))
                    && !context_groups.iter().any(|g| g == "*"))
            {
                continue;
            }
            cache.insert(serialized_name.to_owned(), name.to_owned());
        }
        Ok(cache)
    }

    fn get_cache_key(class: &str, context: &Context) -> String {
        // the cache_key of the context isn't used since it changes with each nesting path
        match context.get_str(GROUPS) {
            Some(groups) if !matches!(groups, Value::Null) => format!(
                "{class}{}",
                php_value::serialize::serialize(groups).to_string_lossy()
            ),
            _ => class.to_owned(),
        }
    }
}

impl NameConverterInterface for MetadataAwareNameConverter {
    fn normalize(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        // stdClass has no metadata and its properties can have any name
        let Some(class) = class.filter(|c| *c != "stdClass") else {
            return self.normalize_fallback(property_name, class, format, context);
        };
        let cached = self
            .normalize_cache
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(class)
            .and_then(|entries| entries.iter().find(|(p, _)| p == property_name).cloned());
        let value = if let Some((_, value)) = cached {
            value
        } else {
            let value = self.get_cache_value_for_normalization(property_name, class)?;
            let mut cache = self
                .normalize_cache
                .write()
                .unwrap_or_else(PoisonError::into_inner);
            let entries = cache.entry(class.to_owned()).or_default();
            if entries.len() > 1000 {
                // stop memory leak if there are many keys
                entries.drain(..500);
            }
            entries.push((property_name.to_owned(), value.clone()));
            value
        };
        match value {
            Some(name) => Ok(name),
            None => self.normalize_fallback(property_name, Some(class), format, context),
        }
    }

    fn denormalize(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        let Some(class) = class else {
            return self.denormalize_fallback(property_name, class, format, context);
        };
        let cache_key = Self::get_cache_key(class, context);
        let cached = self
            .denormalize_cache
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cache_key)
            .and_then(|names| names.get(property_name).cloned());
        if let Some(name) = cached {
            return Ok(name);
        }
        let attributes = {
            let known = self
                .attributes_metadata_cache
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&cache_key)
                .cloned();
            if let Some(attributes) = known {
                attributes
            } else {
                let attributes = self.get_cache_value_for_attributes_metadata(class, context)?;
                self.attributes_metadata_cache
                    .write()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(cache_key.clone(), attributes.clone());
                attributes
            }
        };
        if let Some(name) = attributes.get(property_name) {
            self.denormalize_cache
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(cache_key)
                .or_default()
                .insert(property_name.to_owned(), name.clone());
            return Ok(name.clone());
        }
        self.denormalize_fallback(property_name, Some(class), format, context)
    }
}
