//! Port of Symfony\Component\PropertyInfo\PropertyInfoCacheExtractor.php:
//! a PSR-6 cache in front of a `PropertyInfoExtractorInterface`, plus an
//! in-memory copy of each answer.
//!
//! The cache holds PHP values: a list of names, a string, a bool, `null`,
//! or a type as a [`TypeValue`] object. The key is
//! `rawurlencode($method.'.'.serialize($arguments))`, as upstream builds
//! it; the arguments are strings and the context array, which always
//! serialize, so upstream's "not serializable" branch cannot happen. A
//! pool that fails to read an item is asked nothing more for that call:
//! the decorated extractor answers (PHP would throw the pool's
//! exception; a key that `rawurlencode()` made is always a valid PSR-6
//! key, so only a broken pool fails).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info PropertyInfoCacheExtractor.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php_value::deep_clone::{DeepCloner, NotInstantiable};
use php_value::serialize::serialize;
use php_value::url::rawurlencode;
use php_value::{Object, PhpArray, PhpObject, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_type_info::{Exception, Type};

use crate::{
    Context, PropertyAccessExtractor, PropertyDescriptionExtractor, PropertyInfoExtractorInterface,
    PropertyInitializableExtractor, PropertyListExtractor, PropertyNameExtractor,
    PropertyTypeExtractor,
};

/// A [`Type`] as the PHP object a cache stores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeValue(pub Type);

impl PhpObject for TypeValue {
    fn class(&self) -> &str {
        self.0.php_class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn deep_clone(&self, _cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Ok(Arc::new(self.clone()))
    }
}

/// Adds a PSR-6 cache layer on top of an extractor.
pub struct PropertyInfoCacheExtractor<E, P> {
    property_info_extractor: E,
    cache_item_pool: P,
    array_cache: Mutex<HashMap<Vec<u8>, Value>>,
}

impl<E, P> fmt::Debug for PropertyInfoCacheExtractor<E, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PropertyInfoCacheExtractor")
            .finish_non_exhaustive()
    }
}

/// `[$class, $property, $context]` (or `[$class, $context]`) as PHP
/// serializes it, prefixed with the method name and URL-encoded.
fn cache_key(method: &str, class: &str, property: Option<&str>, context: &Context) -> Vec<u8> {
    let mut arguments = vec![Value::from(class)];
    if let Some(property) = property {
        arguments.push(Value::from(property));
    }
    arguments.push(Value::Array(context.to_php_array()));
    let serialized = serialize(&Value::Array(PhpArray::list(arguments)));
    let mut key = format!("{method}.").into_bytes();
    key.extend_from_slice(serialized.as_bytes());
    rawurlencode(&key)
}

fn names_value(names: Option<Vec<String>>) -> Value {
    names.map_or(Value::Null, |names| {
        Value::Array(PhpArray::list(names.into_iter().map(Value::from)))
    })
}

fn value_names(value: &Value) -> Option<Vec<String>> {
    let Value::Array(array) = value else {
        return None;
    };
    array.iter().map(|(_, name)| value_string(name)).collect()
}

fn string_value(string: Option<String>) -> Value {
    string.map_or(Value::Null, Value::from)
}

fn value_string(value: &Value) -> Option<String> {
    match value {
        Value::String(string) => Some(string.to_string_lossy().into_owned()),
        _ => None,
    }
}

fn bool_value(flag: Option<bool>) -> Value {
    flag.map_or(Value::Null, Value::from)
}

fn value_bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        _ => None,
    }
}

fn type_value(ty: Option<Type>) -> Value {
    ty.map_or(Value::Null, |ty| Value::new_object(TypeValue(ty)))
}

fn value_type(value: &Value) -> Option<Type> {
    match value {
        Value::Object(object) => object.downcast_ref::<TypeValue>().map(|t| t.0.clone()),
        _ => None,
    }
}

impl<E, P> PropertyInfoCacheExtractor<E, P>
where
    E: PropertyInfoExtractorInterface + PropertyInitializableExtractor,
    P: CacheItemPoolInterface,
{
    /// `new PropertyInfoCacheExtractor($propertyInfoExtractor,
    /// $cacheItemPool)`.
    pub fn new(property_info_extractor: E, cache_item_pool: P) -> Self {
        Self {
            property_info_extractor,
            cache_item_pool,
            array_cache: Mutex::new(HashMap::new()),
        }
    }

    /// `extract()`: the cached answer, or the decorated extractor's,
    /// which is then cached.
    fn extract<F>(&self, key: Vec<u8>, compute: F) -> Result<Value, Exception>
    where
        F: FnOnce() -> Result<Value, Exception>,
    {
        if let Some(value) = self
            .array_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return Ok(value.clone());
        }

        let Ok(mut item) = self.cache_item_pool.get_item(&key) else {
            return compute();
        };

        let value = if item.is_hit() {
            item.get()
        } else {
            let value = compute()?;
            item.set(value.clone());
            self.cache_item_pool.save(&item);
            value
        };

        self.array_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, value.clone());
        Ok(value)
    }

    /// `extract()` for a question that cannot fail.
    fn extract_infallible<F>(&self, key: Vec<u8>, compute: F) -> Value
    where
        F: FnOnce() -> Value,
    {
        self.extract(key, || Ok(compute())).unwrap_or(Value::Null)
    }
}

impl<E, P> PropertyListExtractor for PropertyInfoCacheExtractor<E, P>
where
    E: PropertyInfoExtractorInterface + PropertyInitializableExtractor,
    P: CacheItemPoolInterface,
{
    fn get_properties(
        &self,
        class: &str,
        context: &Context,
    ) -> Result<Option<Vec<String>>, Exception> {
        let key = cache_key("getProperties", class, None, context);
        self.extract(key, || {
            self.property_info_extractor
                .get_properties(class, context)
                .map(names_value)
        })
        .map(|value| value_names(&value))
    }
}

impl<E, P> PropertyNameExtractor for PropertyInfoCacheExtractor<E, P>
where
    E: PropertyInfoExtractorInterface + PropertyInitializableExtractor + PropertyNameExtractor,
    P: CacheItemPoolInterface,
{
    fn get_property_name(
        &self,
        class: &str,
        method: &str,
        context: &Context,
    ) -> Result<Option<String>, Exception> {
        let key = cache_key("getPropertyName", class, Some(method), context);
        self.extract(key, || {
            self.property_info_extractor
                .get_property_name(class, method, context)
                .map(string_value)
        })
        .map(|value| value_string(&value))
    }
}

impl<E, P> PropertyDescriptionExtractor for PropertyInfoCacheExtractor<E, P>
where
    E: PropertyInfoExtractorInterface + PropertyInitializableExtractor,
    P: CacheItemPoolInterface,
{
    fn get_short_description(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Option<String> {
        let key = cache_key("getShortDescription", class, Some(property), context);
        value_string(&self.extract_infallible(key, || {
            string_value(
                self.property_info_extractor
                    .get_short_description(class, property, context),
            )
        }))
    }

    fn get_long_description(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Option<String> {
        let key = cache_key("getLongDescription", class, Some(property), context);
        value_string(&self.extract_infallible(key, || {
            string_value(
                self.property_info_extractor
                    .get_long_description(class, property, context),
            )
        }))
    }
}

impl<E, P> PropertyTypeExtractor for PropertyInfoCacheExtractor<E, P>
where
    E: PropertyInfoExtractorInterface + PropertyInitializableExtractor,
    P: CacheItemPoolInterface,
{
    fn get_type(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<Type>, Exception> {
        let key = cache_key("getType", class, Some(property), context);
        self.extract(key, || {
            self.property_info_extractor
                .get_type(class, property, context)
                .map(type_value)
        })
        .map(|value| value_type(&value))
    }
}

impl<E, P> PropertyAccessExtractor for PropertyInfoCacheExtractor<E, P>
where
    E: PropertyInfoExtractorInterface + PropertyInitializableExtractor,
    P: CacheItemPoolInterface,
{
    fn is_readable(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<bool>, Exception> {
        let key = cache_key("isReadable", class, Some(property), context);
        self.extract(key, || {
            self.property_info_extractor
                .is_readable(class, property, context)
                .map(bool_value)
        })
        .map(|value| value_bool(&value))
    }

    fn is_writable(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<bool>, Exception> {
        let key = cache_key("isWritable", class, Some(property), context);
        self.extract(key, || {
            self.property_info_extractor
                .is_writable(class, property, context)
                .map(bool_value)
        })
        .map(|value| value_bool(&value))
    }
}

impl<E, P> PropertyInitializableExtractor for PropertyInfoCacheExtractor<E, P>
where
    E: PropertyInfoExtractorInterface + PropertyInitializableExtractor,
    P: CacheItemPoolInterface,
{
    fn is_initializable(&self, class: &str, property: &str, context: &Context) -> Option<bool> {
        let key = cache_key("isInitializable", class, Some(property), context);
        value_bool(&self.extract_infallible(key, || {
            bool_value(
                self.property_info_extractor
                    .is_initializable(class, property, context),
            )
        }))
    }
}
