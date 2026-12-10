//! The `property_accessor` service (feature `dependency-injection`): the
//! constructor a container's class registry gives `PropertyAccessor`, and
//! the accessor as a PHP object, which the services that take it read
//! with [`PropertyAccessorObject::of`].
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, PhpArray, PhpObject, Value};
use symfony_cache::array_adapter::ArrayAdapterObject;
use symfony_cache::php_files_adapter::PhpFilesAdapterObject;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Error;
use symfony_property_info::dependency_injection::reflection_extractor_object::ReflectionExtractorObject;
use symfony_property_info::{PropertyReadInfoExtractor, PropertyWriteInfoExtractor};

use crate::cache::CachePool;
use crate::property_accessor::{
    MAGIC_GET, MAGIC_SET, PropertyAccessor, THROW_ON_INVALID_PROPERTY_PATH,
};

/// `Symfony\Component\PropertyAccess\PropertyAccessor`.
pub const CLASS: &str = "Symfony\\Component\\PropertyAccess\\PropertyAccessor";

/// The classes and interfaces a `PropertyAccessor` is an instance of.
const TYPES: &[&str] = &[
    CLASS,
    "Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface",
];

/// A shared [`PropertyAccessor`] as a PHP object.
#[derive(Debug, Clone)]
pub struct PropertyAccessorObject(pub Arc<PropertyAccessor>);

impl PropertyAccessorObject {
    /// The accessor of a value that holds a `PropertyAccessorObject`.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<PropertyAccessor>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }
}

impl PhpObject for PropertyAccessorObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        TYPES.iter().any(|c| c.eq_ignore_ascii_case(class))
    }
}

fn argument<'a>(arguments: &'a PhpArray, position: i64, name: &str) -> Option<&'a Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .filter(|value| !value.is_null())
}

/// A service this port cannot pass on.
fn not_ported(name: &str, value: &Value) -> Error {
    let class = value
        .as_object()
        .map_or_else(|| value.debug_type(), |object| object.class().to_owned());
    Error::logic(format!(
        "PropertyAccessor takes no {class} as ${name} in this port."
    ))
}

/// The `$cacheItemPool` argument: an `ArrayAdapter` or a
/// `PhpFilesAdapter` pool.
fn cache_pool(value: Option<&Value>) -> Result<Option<Arc<dyn CachePool>>> {
    let Some(value) = value else {
        return Ok(None);
    };
    if let Some(adapter) = ArrayAdapterObject::adapter(value) {
        return Ok(Some(Arc::new(adapter)));
    }
    if let Some(adapter) = value
        .as_object()
        .and_then(|object| object.downcast_ref::<PhpFilesAdapterObject>())
    {
        return Ok(Some(Arc::clone(&adapter.0) as Arc<dyn CachePool>));
    }
    Err(not_ported("cacheItemPool", value))
}

/// `new PropertyAccessor($magicMethodsFlags, $throw, $cacheItemPool,
/// $readInfoExtractor, $writeInfoExtractor)`: the extractors are
/// `ReflectionExtractor` services.
pub fn construct(arguments: &PhpArray) -> Result<Value> {
    let int = |position: i64, name: &str, default: i64| {
        argument(arguments, position, name).map_or(default, php_value::ops::to_int)
    };
    let extractor = |position: i64, name: &str| match argument(arguments, position, name) {
        None => Ok(None),
        Some(value) => ReflectionExtractorObject::of(value)
            .map(Some)
            .ok_or_else(|| not_ported(name, value)),
    };
    let read: Option<Arc<dyn PropertyReadInfoExtractor>> =
        extractor(3, "readInfoExtractor")?.map(|e| e as Arc<dyn PropertyReadInfoExtractor>);
    let write: Option<Arc<dyn PropertyWriteInfoExtractor>> =
        extractor(4, "writeInfoExtractor")?.map(|e| e as Arc<dyn PropertyWriteInfoExtractor>);
    let accessor = PropertyAccessor::new(
        int(0, "magicMethodsFlags", MAGIC_GET | MAGIC_SET),
        int(1, "throw", THROW_ON_INVALID_PROPERTY_PATH),
        cache_pool(argument(arguments, 2, "cacheItemPool"))?,
        read,
        write,
    );
    Ok(Value::new_object(PropertyAccessorObject(Arc::new(
        accessor,
    ))))
}

/// Gives `registry` the constructor of `PropertyAccessor`. A class the
/// registry already has keeps its metadata.
pub fn register_classes(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(construct);
    registry.add_class(metadata);
}
