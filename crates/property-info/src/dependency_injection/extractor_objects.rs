//! The `property_info` and `property_info.constructor_extractor` services:
//! `PropertyInfoExtractor` and [`ConstructorExtractor`] as PHP objects,
//! over the extractor services the container gives (iterables of
//! [`ReflectionExtractorObject`]s and [`ConstructorExtractorObject`]s),
//! read at their first use. The services that take the
//! property info extractor (`PropertyInfoLoader`) read it with
//! [`PropertyInfoExtractorObject::of`].
//!
//! Upstream: none

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_type_info::{Exception, Type};

use super::doc_block_extractor_object::DocBlockExtractorObject;
use super::extractor_service::ExtractorService;
use super::reflection_extractor_object::ReflectionExtractorObject;
use crate::extractor::constructor_extractor::ConstructorExtractor;
use crate::extractor::reflection_extractor::ReflectionExtractor;
use crate::property_info_extractor::first;
use crate::{
    ConstructorArgumentTypeExtractor, Context, PropertyAccessExtractor,
    PropertyDescriptionExtractor, PropertyInfoExtractorInterface, PropertyInitializableExtractor,
    PropertyListExtractor, PropertyNameExtractor, PropertyTypeExtractor,
};

/// `Symfony\Component\PropertyInfo\PropertyInfoExtractor`.
pub const PROPERTY_INFO_EXTRACTOR: &str = "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractor";

/// `Symfony\Component\PropertyInfo\Extractor\ConstructorExtractor`.
pub const CONSTRUCTOR_EXTRACTOR: &str =
    "Symfony\\Component\\PropertyInfo\\Extractor\\ConstructorExtractor";

/// The classes and interfaces a `PropertyInfoExtractor` is an instance of.
const PROPERTY_INFO_TYPES: &[&str] = &[
    PROPERTY_INFO_EXTRACTOR,
    "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyListExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyDescriptionExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyAccessExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyInitializableExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyNameExtractorInterface",
];

/// The classes and interfaces a `ConstructorExtractor` is an instance of.
const CONSTRUCTOR_TYPES: &[&str] = &[
    CONSTRUCTOR_EXTRACTOR,
    "Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface",
];

fn is_one_of(types: &[&str], class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    types.iter().any(|c| c.eq_ignore_ascii_case(class))
}

/// The extractors of an iterable argument, read at their first use: the
/// container cannot resolve an iterator while it creates a service.
/// An extractor the port does not know makes the questions unanswered
/// (and `get_type()` throw a `LogicException`).
struct Lazy<T: ?Sized> {
    iterable: Value,
    role: &'static str,
    cast: fn(&Value) -> Option<Arc<T>>,
    extractors: OnceLock<std::result::Result<Vec<Arc<T>>, String>>,
}

impl<T: ?Sized> Lazy<T> {
    fn new(
        arguments: &PhpArray,
        (position, name, role): (i64, &str, &'static str),
        cast: fn(&Value) -> Option<Arc<T>>,
    ) -> Self {
        Self {
            iterable: argument(arguments, position, name),
            role,
            cast,
            extractors: OnceLock::new(),
        }
    }

    fn get(&self) -> std::result::Result<&[Arc<T>], &str> {
        self.extractors
            .get_or_init(|| {
                values_of(&self.iterable)
                    .and_then(|values| {
                        values
                            .iter()
                            .map(|value| {
                                (self.cast)(value).ok_or_else(|| unknown(value, self.role))
                            })
                            .collect()
                    })
                    .map_err(|error| error.message())
            })
            .as_deref()
            .map_err(String::as_str)
    }

    /// The extractors, or none when they cannot be read.
    fn list(&self) -> &[Arc<T>] {
        self.get().unwrap_or(&[])
    }
}

/// `PropertyInfoExtractor` over the iterables the container gives.
pub struct LazyPropertyInfoExtractor {
    list: Lazy<dyn PropertyListExtractor>,
    types: Lazy<dyn PropertyTypeExtractor>,
    descriptions: Lazy<dyn PropertyDescriptionExtractor>,
    access: Lazy<dyn PropertyAccessExtractor>,
    initializable: Lazy<dyn PropertyInitializableExtractor>,
    names: Lazy<dyn PropertyNameExtractor>,
}

impl std::fmt::Debug for LazyPropertyInfoExtractor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LazyPropertyInfoExtractor")
            .finish_non_exhaustive()
    }
}

impl PropertyListExtractor for LazyPropertyInfoExtractor {
    fn get_properties(
        &self,
        class: &str,
        context: &Context,
    ) -> std::result::Result<Option<Vec<String>>, Exception> {
        first(self.list.list(), |e| e.get_properties(class, context))
    }
}

impl PropertyNameExtractor for LazyPropertyInfoExtractor {
    fn get_property_name(
        &self,
        class: &str,
        method: &str,
        context: &Context,
    ) -> std::result::Result<Option<String>, Exception> {
        first(self.names.list(), |e| {
            e.get_property_name(class, method, context)
        })
    }
}

impl PropertyDescriptionExtractor for LazyPropertyInfoExtractor {
    fn get_short_description(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Option<String> {
        self.descriptions
            .list()
            .iter()
            .find_map(|e| e.get_short_description(class, property, context))
    }

    fn get_long_description(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Option<String> {
        self.descriptions
            .list()
            .iter()
            .find_map(|e| e.get_long_description(class, property, context))
    }
}

impl PropertyTypeExtractor for LazyPropertyInfoExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> std::result::Result<Option<Type>, Exception> {
        for extractor in self
            .types
            .get()
            .map_err(|e| Exception::Logic(e.to_owned()))?
        {
            if let Some(value) = extractor.get_type(class, property, context)? {
                return Ok(Some(value));
            }
        }
        Ok(None)
    }
}

impl PropertyAccessExtractor for LazyPropertyInfoExtractor {
    fn is_readable(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> std::result::Result<Option<bool>, Exception> {
        first(self.access.list(), |e| {
            e.is_readable(class, property, context)
        })
    }

    fn is_writable(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> std::result::Result<Option<bool>, Exception> {
        first(self.access.list(), |e| {
            e.is_writable(class, property, context)
        })
    }
}

impl PropertyInitializableExtractor for LazyPropertyInfoExtractor {
    fn is_initializable(&self, class: &str, property: &str, context: &Context) -> Option<bool> {
        self.initializable
            .list()
            .iter()
            .find_map(|e| e.is_initializable(class, property, context))
    }
}

/// A `PropertyInfoExtractorInterface` that is also a
/// `PropertyInitializableExtractorInterface` and a
/// `PropertyNameExtractorInterface`, as the `property_info`
/// service is (`PropertyInfoExtractor`, or the `PropertyInfoCacheExtractor`
/// that decorates it).
pub trait PropertyInfoService:
    PropertyInfoExtractorInterface
    + PropertyInitializableExtractor
    + PropertyNameExtractor
    + std::fmt::Debug
{
}

impl<T> PropertyInfoService for T where
    T: PropertyInfoExtractorInterface
        + PropertyInitializableExtractor
        + PropertyNameExtractor
        + std::fmt::Debug
{
}

/// The `property_info` service as a PHP object: a `PropertyInfoExtractor`
/// or a `PropertyInfoCacheExtractor`.
#[derive(Debug, Clone)]
pub struct PropertyInfoExtractorObject {
    class: &'static str,
    extractor: Arc<dyn PropertyInfoService>,
}

impl PropertyInfoExtractorObject {
    /// The `PropertyInfoExtractor` `extractor`.
    #[must_use]
    pub fn new(extractor: Arc<LazyPropertyInfoExtractor>) -> Self {
        Self {
            class: PROPERTY_INFO_EXTRACTOR,
            extractor,
        }
    }

    /// The extractor of a value that holds a `PropertyInfoExtractorObject`.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<dyn PropertyInfoService>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.extractor))
    }
}

impl PhpObject for PropertyInfoExtractorObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(self.class)
            || is_one_of(&PROPERTY_INFO_TYPES[1..], class)
    }
}

/// The extractor `PropertyInfoCacheExtractor` decorates, shared.
#[derive(Debug, Clone)]
pub struct SharedPropertyInfo(pub Arc<dyn PropertyInfoService>);

impl PropertyListExtractor for SharedPropertyInfo {
    fn get_properties(
        &self,
        class: &str,
        context: &Context,
    ) -> std::result::Result<Option<Vec<String>>, Exception> {
        self.0.get_properties(class, context)
    }
}

impl PropertyNameExtractor for SharedPropertyInfo {
    fn get_property_name(
        &self,
        class: &str,
        method: &str,
        context: &Context,
    ) -> std::result::Result<Option<String>, Exception> {
        self.0.get_property_name(class, method, context)
    }
}

impl PropertyDescriptionExtractor for SharedPropertyInfo {
    fn get_short_description(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Option<String> {
        self.0.get_short_description(class, property, context)
    }

    fn get_long_description(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Option<String> {
        self.0.get_long_description(class, property, context)
    }
}

impl PropertyTypeExtractor for SharedPropertyInfo {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> std::result::Result<Option<Type>, Exception> {
        self.0.get_type(class, property, context)
    }
}

impl PropertyAccessExtractor for SharedPropertyInfo {
    fn is_readable(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> std::result::Result<Option<bool>, Exception> {
        self.0.is_readable(class, property, context)
    }

    fn is_writable(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> std::result::Result<Option<bool>, Exception> {
        self.0.is_writable(class, property, context)
    }
}

impl PropertyInitializableExtractor for SharedPropertyInfo {
    fn is_initializable(&self, class: &str, property: &str, context: &Context) -> Option<bool> {
        self.0.is_initializable(class, property, context)
    }
}

/// `Symfony\Component\PropertyInfo\PropertyInfoCacheExtractor`.
pub const PROPERTY_INFO_CACHE_EXTRACTOR: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyInfoCacheExtractor";

/// `new PropertyInfoCacheExtractor($propertyInfoExtractor,
/// $cacheItemPool)`: the pool is the one `pool_of` finds in the value the
/// container gives.
///
/// # Errors
///
/// An extractor or a pool the port does not know.
pub fn construct_property_info_cache_extractor<P>(
    arguments: &PhpArray,
    pool_of: impl Fn(&Value) -> Option<P>,
) -> Result<Value>
where
    P: psr_cache::CacheItemPoolInterface + Send + Sync + 'static,
{
    let argument = |i: i64, name: &str| {
        arguments
            .get(&Key::Int(i))
            .or_else(|| arguments.get(&Key::from(name)))
            .cloned()
            .unwrap_or_default()
    };
    let inner = argument(0, "propertyInfoExtractor");
    let Some(extractor) = PropertyInfoExtractorObject::of(&inner) else {
        return Err(unknown(&inner, "property info extractor"));
    };
    let pool = argument(1, "cacheItemPool");
    let Some(pool) = pool_of(&pool) else {
        return Err(Error::logic(format!(
            "A cache pool of class \"{}\" is not ported for PropertyInfoCacheExtractor.",
            pool.debug_type()
        )));
    };
    let cache = crate::PropertyInfoCacheExtractor::new(SharedPropertyInfo(extractor), pool);
    Ok(Value::new_object(PropertyInfoExtractorObject {
        class: PROPERTY_INFO_CACHE_EXTRACTOR,
        extractor: Arc::new(cache),
    }))
}

/// `ConstructorExtractor` over the iterable the container gives.
pub struct LazyConstructorExtractor(Lazy<dyn ConstructorArgumentTypeExtractor>);

impl std::fmt::Debug for LazyConstructorExtractor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LazyConstructorExtractor")
            .finish_non_exhaustive()
    }
}

impl PropertyTypeExtractor for LazyConstructorExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> std::result::Result<Option<Type>, Exception> {
        let extractors = self.0.get().map_err(|e| Exception::Logic(e.to_owned()))?;
        ConstructorExtractor::new(extractors.to_vec()).get_type(class, property, context)
    }
}

/// The `property_info.constructor_extractor` service as a PHP object.
#[derive(Debug, Clone)]
pub struct ConstructorExtractorObject(pub Arc<LazyConstructorExtractor>);

impl PhpObject for ConstructorExtractorObject {
    fn class(&self) -> &str {
        CONSTRUCTOR_EXTRACTOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(CONSTRUCTOR_TYPES, class)
    }
}

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_else(|| Value::Array(PhpArray::new()))
}

/// The values of an `iterable` argument (an array or the container's
/// `RewindableGenerator`).
pub(crate) fn values_of(iterable: &Value) -> Result<Vec<Value>> {
    if let Some(generator) =
        symfony_dependency_injection::object::downcast::<RewindableGenerator>(iterable)
    {
        return generator
            .get_iterator()
            .map(|item| item.map(|(_, value)| value))
            .collect();
    }
    match iterable {
        Value::Array(array) => Ok(array.values().cloned().collect()),
        _ => Err(Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "Argument must be of type iterable, {} given",
                iterable.debug_type()
            ),
        )),
    }
}

/// An extractor service the port does not know.
fn unknown(value: &Value, role: &str) -> Error {
    Error::logic(format!(
        "A {role} of class \"{}\" is not ported: only the ported extractors can be used.",
        value.debug_type()
    ))
}

fn reflection<T: ?Sized>(
    value: &Value,
    cast: impl Fn(Arc<ReflectionExtractor>) -> Arc<T>,
) -> Option<Arc<T>> {
    ReflectionExtractorObject::of(value).map(cast)
}

/// `new PropertyInfoExtractor($listExtractors, $typeExtractors,
/// $descriptionExtractors, $accessExtractors, $initializableExtractors,
/// $propertyNameExtractors)`.
pub fn construct_property_info_extractor(arguments: &PhpArray) -> Value {
    let extractor = LazyPropertyInfoExtractor {
        list: Lazy::new(arguments, (0, "listExtractors", "list extractor"), |v| {
            reflection(v, |e| e as Arc<dyn PropertyListExtractor>)
                .or_else(|| ExtractorService::of(v)?.list.clone())
        }),
        types: Lazy::new(arguments, (1, "typeExtractors", "type extractor"), |v| {
            reflection(v, |e| e as Arc<dyn PropertyTypeExtractor>)
                .or_else(|| {
                    let object = v
                        .as_object()?
                        .downcast_ref::<ConstructorExtractorObject>()?;
                    Some(Arc::clone(&object.0) as Arc<dyn PropertyTypeExtractor>)
                })
                .or_else(|| ExtractorService::of(v)?.types.clone())
                .or_else(|| Some(Arc::clone(&DocBlockExtractorObject::of(v)?.types)))
        }),
        descriptions: Lazy::new(
            arguments,
            (2, "descriptionExtractors", "description extractor"),
            |v| Some(Arc::clone(&DocBlockExtractorObject::of(v)?.descriptions)),
        ),
        access: Lazy::new(
            arguments,
            (3, "accessExtractors", "access extractor"),
            |v| {
                reflection(v, |e| e as Arc<dyn PropertyAccessExtractor>)
                    .or_else(|| ExtractorService::of(v)?.access.clone())
            },
        ),
        initializable: Lazy::new(
            arguments,
            (4, "initializableExtractors", "initializable extractor"),
            |v| {
                reflection(v, |e| e as Arc<dyn PropertyInitializableExtractor>)
                    .or_else(|| ExtractorService::of(v)?.initializable.clone())
            },
        ),
        names: Lazy::new(
            arguments,
            (5, "propertyNameExtractors", "property name extractor"),
            |v| {
                reflection(v, |e| e as Arc<dyn PropertyNameExtractor>)
                    .or_else(|| ExtractorService::of(v)?.names.clone())
            },
        ),
    };
    Value::new_object(PropertyInfoExtractorObject::new(Arc::new(extractor)))
}

/// `new ConstructorExtractor($extractors)`.
pub fn construct_constructor_extractor(arguments: &PhpArray) -> Value {
    let extractors = Lazy::new(
        arguments,
        (0, "extractors", "constructor argument type extractor"),
        |v| {
            reflection(v, |e| e as Arc<dyn ConstructorArgumentTypeExtractor>)
                .or_else(|| Some(Arc::clone(&DocBlockExtractorObject::of(v)?.constructor)))
        },
    );
    Value::new_object(ConstructorExtractorObject(Arc::new(
        LazyConstructorExtractor(extractors),
    )))
}
