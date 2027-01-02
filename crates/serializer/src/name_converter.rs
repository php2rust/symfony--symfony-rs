//! Port of Symfony\Component\Serializer\NameConverter\*.php: what turns a
//! property name into the key of the normalized data and back.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer NameConverter/NameConverterInterface.php NameConverter/CamelCaseToSnakeCaseNameConverter.php NameConverter/SnakeCaseToCamelCaseNameConverter.php NameConverter/MetadataAwareNameConverter.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use php2rs_compatibility_tools::value::Value;

use crate::exception::Error;
use crate::mapping::factory::ClassMetadataFactoryInterface;
use crate::mapping::loader::accessor_collision_resolver::lcfirst;
use crate::normalizer::abstract_normalizer::{
    ENABLE_DEFAULT_GROUPS, GROUPS, default_groups, with_default_groups,
};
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
/// `$normalizeCache`: class and groups => attribute => serialized name.
type NormalizeCache = HashMap<String, NormalizeCacheEntry>;
/// `$attributesMetadataCache`: class and groups => serialized name =>
/// attribute.
type AttributesMetadataCache = HashMap<String, HashMap<String, String>>;

/// `MetadataAwareNameConverter::$sharedNormalizeCache`.
static SHARED_NORMALIZE_CACHE: LazyLock<RwLock<HashMap<String, NormalizeCache>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));
/// `MetadataAwareNameConverter::$sharedAttributesMetadataCache`.
static SHARED_ATTRIBUTES_METADATA_CACHE: LazyLock<
    RwLock<HashMap<String, AttributesMetadataCache>>,
> = LazyLock::new(|| RwLock::new(HashMap::new()));

fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(PoisonError::into_inner)
}

fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(PoisonError::into_inner)
}

/// `$cache[$cacheKey][$propertyName] ?? null`, where the inner `None`
/// stands for the `false` of a name that the metadata does not give.
#[expect(
    clippy::option_option,
    reason = "a missing entry and a name without metadata differ"
)]
fn cached_name(
    cache: &NormalizeCache,
    cache_key: &str,
    property_name: &str,
) -> Option<Option<String>> {
    cache
        .get(cache_key)?
        .iter()
        .find(|(name, _)| name == property_name)
        .map(|(_, value)| value.clone())
}

/// `$cache[$cacheKey][$propertyName] = $value`.
fn cache_name(
    cache: &mut NormalizeCache,
    cache_key: &str,
    property_name: &str,
    value: Option<String>,
) {
    let entries = cache.entry(cache_key.to_owned()).or_default();
    if entries.len() > 1000 {
        // stop memory leak if there are many keys
        entries.drain(..500);
    }
    entries.push((property_name.to_owned(), value));
}

/// `(array) ($context[AbstractNormalizer::GROUPS] ?? [])`.
fn context_groups(context: &Context) -> Vec<String> {
    match context.get_str(GROUPS) {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(groups)) => groups
            .values()
            .filter_map(|g| g.to_php_string().map(|s| s.to_string_lossy().into_owned()))
            .collect(),
        Some(other) => other
            .to_php_string()
            .map_or_default(|s| vec![s.to_string_lossy().into_owned()]),
    }
}

/// `$context[AbstractNormalizer::ENABLE_DEFAULT_GROUPS] ?? false`.
fn enable_default_groups(context: &Context) -> bool {
    context
        .get_str(ENABLE_DEFAULT_GROUPS)
        .is_some_and(Value::is_truthy)
}

/// The groups of the context for `class`: both default groups as soon as
/// one of them is requested, when they are enabled.
fn groups_for_class(class: &str, context: &Context) -> Vec<String> {
    with_default_groups(
        context_groups(context),
        enable_default_groups(context),
        &default_groups(class),
    )
}

/// `MetadataAwareNameConverter`: the serialized names of the class
/// metadata, else a fallback converter.
pub struct MetadataAwareNameConverter {
    metadata_factory: Arc<dyn ClassMetadataFactoryInterface>,
    fallback_name_converter: Option<Arc<dyn NameConverterInterface>>,
    shared_cache_key: Option<String>,
    normalize_cache: RwLock<NormalizeCache>,
    denormalize_cache: RwLock<HashMap<String, HashMap<String, String>>>,
    attributes_metadata_cache: RwLock<AttributesMetadataCache>,
}

impl fmt::Debug for MetadataAwareNameConverter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MetadataAwareNameConverter")
            .field("shared_cache_key", &self.shared_cache_key)
            .finish_non_exhaustive()
    }
}

/// `clone $nameConverter`.
impl Clone for MetadataAwareNameConverter {
    fn clone(&self) -> Self {
        Self {
            metadata_factory: self.metadata_factory.clone(),
            fallback_name_converter: self.fallback_name_converter.clone(),
            shared_cache_key: self.shared_cache_key.clone(),
            normalize_cache: RwLock::new(read(&self.normalize_cache).clone()),
            denormalize_cache: RwLock::new(read(&self.denormalize_cache).clone()),
            attributes_metadata_cache: RwLock::new(read(&self.attributes_metadata_cache).clone()),
        }
    }
}

impl MetadataAwareNameConverter {
    /// How many classes `$denormalizeCache` holds.
    pub fn denormalize_cache_len(&self) -> usize {
        read(&self.denormalize_cache).len()
    }

    /// How many classes `$attributesMetadataCache` holds.
    pub fn attributes_metadata_cache_len(&self) -> usize {
        read(&self.attributes_metadata_cache).len()
    }

    /// How many property names each entry of `$normalizeCache` holds.
    pub fn normalize_cache_lens(&self) -> Vec<usize> {
        read(&self.normalize_cache).values().map(Vec::len).collect()
    }

    /// How many property names each entry of
    /// `self::$sharedNormalizeCache[$sharedCacheKey]` holds.
    pub fn shared_normalize_cache_lens(shared_cache_key: &str) -> Vec<usize> {
        read(&SHARED_NORMALIZE_CACHE)
            .get(shared_cache_key)
            .into_iter()
            .flat_map(HashMap::values)
            .map(Vec::len)
            .collect()
    }

    /// Whether `$normalizeCache` is `[]`.
    pub fn normalize_cache_is_empty(&self) -> bool {
        read(&self.normalize_cache).is_empty()
    }

    /// `array_sum(array_map('count', $denormalizeCache))`.
    pub fn denormalize_cache_entry_count(&self) -> usize {
        read(&self.denormalize_cache)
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
            shared_cache_key: None,
            normalize_cache: RwLock::new(HashMap::new()),
            denormalize_cache: RwLock::new(HashMap::new()),
            attributes_metadata_cache: RwLock::new(HashMap::new()),
        }
    }

    /// The `$sharedCacheKey` argument: converters created with the same
    /// key share the names they resolve, so they must use the same
    /// metadata.
    #[must_use]
    pub fn with_shared_cache_key(mut self, shared_cache_key: Option<String>) -> Self {
        self.shared_cache_key = shared_cache_key;
        self
    }

    fn get_cache_value_for_normalization(
        &self,
        property_name: &str,
        class: &str,
        context: &Context,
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
        let groups = groups_for_class(class, context);
        let serialized_name = attribute.get_serialized_name_for_groups(&groups);
        if serialized_name.is_some() && attribute.get_serialized_path_for_groups(&groups).is_some()
        {
            return Err(Error::logic(format!(
                "Found SerializedName and SerializedPath attributes on property \"{property_name}\" of class \"{class}\"."
            )));
        }
        Ok(serialized_name.map(str::to_owned))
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
        let groups = groups_for_class(class, context);
        let enable_default_groups = enable_default_groups(context);
        let requested = |group: &String| groups.contains(group);
        let mut cache = HashMap::new();
        for attribute in metadata.get_attributes_metadata() {
            let name = attribute.get_name();
            let Some(serialized_name) = attribute.get_serialized_name_for_groups(&groups) else {
                continue;
            };
            if attribute.get_serialized_path_for_groups(&groups).is_some() {
                return Err(Error::logic(format!(
                    "Found SerializedName and SerializedPath attributes on property \"{name}\" of class \"{class}\"."
                )));
            }
            let metadata_groups = attribute.get_groups();
            if groups.is_empty() {
                let same_name_metadata = metadata.attribute(serialized_name);
                // without groups to tell them apart, the attribute using that name for itself wins
                if !metadata_groups.is_empty()
                    && same_name_metadata.is_some_and(|m| m.get_serialized_name().is_none())
                {
                    continue;
                }
            } else if !groups.iter().any(|g| g == "*") {
                // without the flag, ungrouped attributes are skipped as soon as groups are requested, even with '*'
                let selected = if metadata_groups.is_empty() {
                    enable_default_groups && default_groups(class).iter().any(requested)
                } else {
                    metadata_groups.iter().any(requested)
                };
                if !selected {
                    continue;
                }
            } else if metadata_groups.is_empty() && !enable_default_groups {
                continue;
            }
            cache.insert(serialized_name.to_owned(), name.to_owned());
        }
        Ok(cache)
    }

    /// `getCacheKey($class, $context)`, without the hash that keeps
    /// PHP's keys short.
    fn get_cache_key(class: &str, context: &Context) -> String {
        // the cache_key of the context isn't used since it changes with each nesting path
        let mut key = class.to_owned();
        if let Some(groups) = context.get_str(GROUPS).filter(|g| !g.is_null()) {
            key.push(' ');
            key.push_str(
                &php2rs_compatibility_tools::value::serialize::serialize(groups).to_string_lossy(),
            );
        }
        if let Some(enabled) = context
            .get_str(ENABLE_DEFAULT_GROUPS)
            .filter(|enabled| enabled.is_truthy())
        {
            key.push(' ');
            key.push_str(
                &php2rs_compatibility_tools::value::serialize::serialize(enabled).to_string_lossy(),
            );
        }
        key
    }

    /// The serialized name that the metadata gives to `property_name`,
    /// from the caches when it is known.
    fn normalized_name(
        &self,
        property_name: &str,
        class: &str,
        context: &Context,
    ) -> Result<Option<String>> {
        // Avoid retaining arbitrarily long keys from the input: denormalizing also calls this method with the keys of the input.
        if property_name.len() > 256 {
            return self.get_cache_value_for_normalization(property_name, class, context);
        }
        let cache_key = Self::get_cache_key(class, context);
        let known = cached_name(&read(&self.normalize_cache), &cache_key, property_name);
        if let Some(value) = known {
            return Ok(value);
        }
        let shared = self.shared_cache_key.as_deref().and_then(|key| {
            cached_name(
                read(&SHARED_NORMALIZE_CACHE).get(key)?,
                &cache_key,
                property_name,
            )
        });
        let value = if let Some(value) = shared {
            value
        } else {
            let value = self.get_cache_value_for_normalization(property_name, class, context)?;
            if let Some(key) = &self.shared_cache_key {
                cache_name(
                    write(&SHARED_NORMALIZE_CACHE)
                        .entry(key.clone())
                        .or_default(),
                    &cache_key,
                    property_name,
                    value.clone(),
                );
            }
            value
        };
        cache_name(
            &mut write(&self.normalize_cache),
            &cache_key,
            property_name,
            value.clone(),
        );
        Ok(value)
    }

    /// `$attributesMetadataCache[$cacheKey]`: serialized name =>
    /// attribute, from the caches when it is known.
    fn attributes_metadata(
        &self,
        cache_key: &str,
        class: &str,
        context: &Context,
    ) -> Result<HashMap<String, String>> {
        if let Some(attributes) = read(&self.attributes_metadata_cache).get(cache_key) {
            return Ok(attributes.clone());
        }
        let shared = self.shared_cache_key.as_deref().and_then(|key| {
            read(&SHARED_ATTRIBUTES_METADATA_CACHE)
                .get(key)?
                .get(cache_key)
                .cloned()
        });
        let attributes = if let Some(attributes) = shared {
            attributes
        } else {
            let attributes = self.get_cache_value_for_attributes_metadata(class, context)?;
            if let Some(key) = &self.shared_cache_key {
                write(&SHARED_ATTRIBUTES_METADATA_CACHE)
                    .entry(key.clone())
                    .or_default()
                    .insert(cache_key.to_owned(), attributes.clone());
            }
            attributes
        };
        write(&self.attributes_metadata_cache).insert(cache_key.to_owned(), attributes.clone());
        Ok(attributes)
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
        let Some(known_class) = class.filter(|c| *c != "stdClass") else {
            return self.normalize_fallback(property_name, class, format, context);
        };
        match self.normalized_name(property_name, known_class, context)? {
            Some(name) => Ok(name),
            None => self.normalize_fallback(property_name, class, format, context),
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
        let cached = read(&self.denormalize_cache)
            .get(&cache_key)
            .and_then(|names| names.get(property_name).cloned());
        if let Some(name) = cached {
            return Ok(name);
        }
        let attributes = self.attributes_metadata(&cache_key, class, context)?;
        if let Some(name) = attributes.get(property_name) {
            write(&self.denormalize_cache)
                .entry(cache_key)
                .or_default()
                .insert(property_name.to_owned(), name.clone());
            return Ok(name.clone());
        }
        self.denormalize_fallback(property_name, Some(class), format, context)
    }
}
