//! The `property_accessor` service (feature `dependency-injection`): the
//! constructor a container's class registry gives `PropertyAccessor`, and
//! the accessor as a PHP object, which the services that take it read
//! with [`PropertyAccessorObject::of`]. Code in PHP style calls the methods
//! of the object by their names.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value, ops};
use symfony_cache::array_adapter::ArrayAdapterObject;
use symfony_cache::null_adapter::NullAdapterObject;
use symfony_cache::php_files_adapter::PhpFilesAdapterObject;
use symfony_dependency_injection::Result as ContainerResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::exception::Error;
use symfony_property_info::dependency_injection::reflection_extractor_object::ReflectionExtractorObject;
use symfony_property_info::{PropertyReadInfoExtractor, PropertyWriteInfoExtractor};

use crate::cache::CachePool;
use crate::property_accessor::{
    MAGIC_GET, MAGIC_SET, PropertyAccessor, PropertyAccessorInterface as _,
    THROW_ON_INVALID_PROPERTY_PATH,
};
use crate::property_path::PropertyPath;
use crate::property_path_builder::PathArg;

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

    /// The method `name` (in lower case); `None` when there is no such
    /// method.
    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !matches!(name, "getvalue" | "setvalue" | "isreadable" | "iswritable") {
            return None;
        }
        let (Some(target), Some(path)) = (arguments.first(), arguments.get(1)) else {
            let message = format!(
                "Too few arguments to function {CLASS}::{name}(), {} passed",
                arguments.len()
            );
            return Some(Err(Thrown::new("ArgumentCountError", message, 0)));
        };
        Some(self.run(name, target, path, arguments.get(2)))
    }

    fn run(
        &self,
        name: &str,
        target: &Value,
        path: &Value,
        value: Option<&Value>,
    ) -> Result<Value, Thrown> {
        let object = path
            .as_object()
            .and_then(|object| object.downcast_ref::<PropertyPath>());
        let text;
        let path = if let Some(path) = object {
            PathArg::from(path)
        } else {
            text = ops::to_string(path)?.to_string_lossy().into_owned();
            PathArg::from(text.as_str())
        };
        match name {
            "getvalue" => self.0.get_value(target, path),
            "isreadable" => self.0.is_readable(target, path).map(Value::from),
            "iswritable" => self.0.is_writable(target, path).map(Value::from),
            _ => {
                // PHP changes the array of the caller through a reference,
                // which a call by name does not have.
                if target.as_object().is_none() {
                    return Err(Thrown::new(
                        "LogicException",
                        "setValue() of an array is not possible with a call by name in this port.",
                        0,
                    ));
                }
                self.0
                    .set_value(
                        &mut target.clone(),
                        path,
                        value.cloned().unwrap_or_default(),
                    )
                    .map(|()| Value::Null)
            }
        }
        .map_err(|error| error.to_thrown())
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

    fn methods(&self) -> Vec<String> {
        ["getValue", "setValue", "isReadable", "isWritable"]
            .map(str::to_owned)
            .into()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.call(&name.to_ascii_lowercase(), arguments)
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
fn cache_pool(value: Option<&Value>) -> ContainerResult<Option<Arc<dyn CachePool>>> {
    let Some(value) = value else {
        return Ok(None);
    };
    if let Some(adapter) = ArrayAdapterObject::adapter(value) {
        return Ok(Some(Arc::new(adapter)));
    }
    // A `NullAdapter` (what `createCache()` gives) never hits and keeps
    // nothing: the accessor works as without a pool.
    if value
        .as_object()
        .is_some_and(|object| object.downcast_ref::<NullAdapterObject>().is_some())
    {
        return Ok(None);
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
/// $readInfoExtractor, $writeInfoExtractor, $wildcardReads)`: the extractors are
/// `ReflectionExtractor` services.
pub fn construct(arguments: &PhpArray) -> ContainerResult<Value> {
    let int = |position: i64, name: &str, default: i64| {
        argument(arguments, position, name).map_or(default, ops::to_int)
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
    )
    .with_wildcard_reads(argument(arguments, 5, "wildcardReads").is_some_and(Value::is_truthy));
    Ok(Value::new_object(PropertyAccessorObject(Arc::new(
        accessor,
    ))))
}

/// `PropertyAccessor::createCache($namespace, $defaultLifetime, $version,
/// $logger)`: a `NullAdapter`, as PHP without `APCu` gives (see
/// [`PropertyAccessor::create_cache`]).
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a static method implementation"
)]
fn create_cache(arguments: &PhpArray) -> ContainerResult<Value> {
    let string = |position: i64, name: &str| {
        argument(arguments, position, name)
            .and_then(Value::to_php_string)
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
    };
    let default_lifetime = argument(arguments, 1, "defaultLifetime").map_or(0, ops::to_int);
    let _adapter = PropertyAccessor::create_cache(
        &string(0, "namespace"),
        default_lifetime,
        &string(2, "version"),
    );
    Ok(Value::new_object(NullAdapterObject))
}

/// Gives `registry` the constructor of `PropertyAccessor` and its static
/// `createCache()` (the factory of `cache.property_access`). A class the
/// registry already has keeps its metadata.
pub fn register_classes(registry: &mut ClassRegistry) {
    let mut metadata = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(construct);
    let implementation = MethodMetadata::default()
        .with_implementation(create_cache)
        .implementation;
    match metadata
        .methods
        .iter_mut()
        .find(|m| m.name.eq_ignore_ascii_case("createCache"))
    {
        Some(method) => method.implementation = implementation,
        None => metadata.methods.push(
            MethodMetadata::public("createCache")
                .with_static(true)
                .with_return_type("Symfony\\Component\\Cache\\Adapter\\AdapterInterface")
                .with_implementation(create_cache),
        ),
    }
    registry.add_class(metadata);
}
