//! Port of Symfony\Bundle\FrameworkBundle\CacheWarmer\SerializerCacheWarmer.php:
//! warms up the serializer metadata of the classes the XML, YAML and
//! attribute loaders map, in the PHP file of a `PhpArrayAdapter`. The
//! `serializer.mapping.cache_warmer` service is created with the other
//! cache warmers and is optional.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle CacheWarmer/SerializerCacheWarmer.php

use std::sync::{Arc, Once};

use php_value::object::GenericObject;
use php_value::value::{Object, PhpObject, Thrown};
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_cache::ArrayAdapter;
use symfony_cache::cache_warmer::abstract_php_file_cache_warmer;
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};
use symfony_serializer::ClassOrObject;
use symfony_serializer::dependency_injection::service_objects::Shared;
use symfony_serializer::mapping::factory::{
    CacheClassMetadataFactory, ClassMetadataFactory, ClassMetadataFactoryInterface,
};
use symfony_serializer::mapping::loader::{LoaderChain, LoaderInterface};
use symfony_serializer::mapping::serialization::{
    ATTRIBUTE_METADATA, CLASS_DISCRIMINATOR_MAPPING, CLASS_METADATA, ClassMetadataObject,
    class_metadata_of,
};
use symfony_var_exporter::Error as ExportError;
use symfony_var_exporter::deep_clone::{
    Build, Describe, Property, Restored, State, register_resolver,
};

/// `SerializerCacheWarmer::class`.
pub const SERIALIZER_CACHE_WARMER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\SerializerCacheWarmer";

const ABSTRACT_PHP_FILE_CACHE_WARMER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\AbstractPhpFileCacheWarmer";

/// `SerializerCacheWarmer`: the serializer metadata loaders and the PHP
/// file of the metadata cache.
#[derive(Debug)]
pub struct SerializerCacheWarmer {
    loaders: Value,
    php_array_file: String,
}

impl SerializerCacheWarmer {
    /// `new SerializerCacheWarmer($loaders, $phpArrayFile)`.
    pub const fn new(loaders: Value, php_array_file: String) -> Self {
        Self {
            loaders,
            php_array_file,
        }
    }

    /// The metadata loaders (an array of loader services).
    pub const fn loaders(&self) -> &Value {
        &self.loaders
    }

    /// The PHP file of the metadata cache.
    pub fn php_array_file(&self) -> &str {
        &self.php_array_file
    }

    /// `isOptional()`.
    pub const fn is_optional() -> bool {
        true
    }

    /// `warmUp($cacheDir, $buildDir)`: nothing to do without a build
    /// directory (`doWarmUp()` returns false). Returns the classes to
    /// preload (none).
    ///
    /// # Errors
    ///
    /// A loader that is not a serializer loader, what loading the
    /// metadata of an existing class throws, and the adapter's errors.
    pub fn warm_up(&self, _cache_dir: &str, build_dir: Option<&str>) -> Result<Value, Thrown> {
        register_exported_classes();
        let classes =
            abstract_php_file_cache_warmer::warm_up(&self.php_array_file, |array_adapter| {
                self.do_warm_up(array_adapter, build_dir)
            })?;
        Ok(Value::Array(PhpArray::list(
            classes.into_iter().map(Value::from),
        )))
    }

    /// The loaders of `$loaders`.
    fn loader_list(&self) -> Result<Vec<Arc<dyn LoaderInterface>>, Thrown> {
        let Value::Array(loaders) = &self.loaders else {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "{SERIALIZER_CACHE_WARMER}::__construct(): Argument #1 ($loaders) must be of type array, {} given",
                    self.loaders.debug_type()
                ),
                0,
            ));
        };
        loaders
            .values()
            .map(|loader| {
                Shared::<dyn LoaderInterface>::of(loader).ok_or_else(|| {
                    Thrown::new(
                        "LogicException",
                        format!(
                            "{SERIALIZER_CACHE_WARMER} takes no {} as a loader in this port.",
                            loader
                                .as_object()
                                .map_or_else(|| loader.debug_type(), |o| o.class().to_owned())
                        ),
                        0,
                    )
                })
            })
            .collect()
    }

    /// `doWarmUp($cacheDir, $arrayAdapter, $buildDir)`.
    fn do_warm_up(
        &self,
        array_adapter: &ArrayAdapter,
        build_dir: Option<&str>,
    ) -> Result<bool, Thrown> {
        if build_dir.is_none_or(|dir| dir.is_empty() || dir == "0") {
            return Ok(false);
        }
        let loaders = self.loader_list()?;
        if loaders.is_empty() {
            return Ok(true);
        }

        let metadata_factory = CacheClassMetadataFactory::new(
            Arc::new(ClassMetadataFactory::new(Arc::new(LoaderChain::new(
                loaders.clone(),
            )))),
            Arc::new(array_adapter.clone()),
        );

        for loader in extract_supported_loaders(&loaders) {
            let mapped_classes = loader
                .mapped_classes()
                .unwrap_or_else(|| Ok(Vec::new()))
                .map_err(|e| e.to_thrown())?;
            for mapped_class in mapped_classes {
                if let Err(e) =
                    metadata_factory.get_metadata_for(ClassOrObject::Class(&mapped_class))
                {
                    abstract_php_file_cache_warmer::ignore_autoload_exception(
                        &mapped_class,
                        e.to_thrown(),
                    )?;
                }
            }
        }

        Ok(true)
    }
}

/// `extractSupportedLoaders($loaders)`: the loaders with
/// `getMappedClasses()`, and those of the chains among them.
fn extract_supported_loaders(
    loaders: &[Arc<dyn LoaderInterface>],
) -> Vec<Arc<dyn LoaderInterface>> {
    let mut supported_loaders = Vec::new();

    for loader in loaders {
        if loader.mapped_classes().is_some() {
            supported_loaders.push(Arc::clone(loader));
        } else if let Some(chained) = loader.chained_loaders() {
            supported_loaders.extend(extract_supported_loaders(chained));
        }
    }

    supported_loaders
}

const PROPERTY_PATH: &str = "Symfony\\Component\\PropertyAccess\\PropertyPath";

/// The classes of the serializer's metadata objects; all their
/// properties are private.
const METADATA_CLASSES: [&str; 4] = [
    CLASS_METADATA,
    ATTRIBUTE_METADATA,
    CLASS_DISCRIMINATOR_MAPPING,
    PROPERTY_PATH,
];

/// Whether `value` is the default value of the property `name` of
/// `class` (`ClassMetadata` and `AttributeMetadata` give their
/// properties defaults; the others are constructor-promoted).
fn is_default(class: &str, name: &[u8], value: &Value) -> bool {
    let empty_array = matches!(value, Value::Array(array) if array.is_empty());
    if class.eq_ignore_ascii_case(CLASS_METADATA) {
        return match name {
            b"attributesMetadata" => empty_array,
            b"classDiscriminatorMapping" => value.is_null(),
            _ => false,
        };
    }
    if class.eq_ignore_ascii_case(ATTRIBUTE_METADATA) {
        return match name {
            b"groups" | b"normalizationContexts" | b"denormalizationContexts" => empty_array,
            b"maxDepth" | b"serializedName" | b"serializedPath" => value.is_null(),
            b"ignore" => matches!(value, Value::Bool(false)),
            _ => false,
        };
    }
    false
}

/// A property name as PHP mangles a private one (`"\0{class}\0{name}"`),
/// split into its scope and name; a plain name is in `class`'s scope.
fn unmangle<'a>(class: &'a str, key: &'a [u8]) -> (String, &'a [u8]) {
    if let [0, rest @ ..] = key
        && let Some(end) = rest.iter().position(|b| *b == 0)
    {
        let scope = String::from_utf8_lossy(&rest[..end]).into_owned();
        let scope = if scope == "*" {
            class.to_owned()
        } else {
            scope
        };
        return (scope, &rest[end + 1..]);
    }
    (class.to_owned(), key)
}

/// `"\0{class}\0{name}"`.
fn mangle(class: &str, name: &[u8]) -> Key {
    let mut bytes = Vec::with_capacity(class.len() + name.len() + 2);
    bytes.push(0);
    bytes.extend_from_slice(class.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(name);
    Key::Str(PhpString::from(bytes))
}

/// How `symfony-var-exporter` exports the serializer's metadata objects
/// (`ClassMetadata`, `AttributeMetadata`, `ClassDiscriminatorMapping`,
/// `PropertyPath`) and builds them back: the objects `unserialize()`
/// would make, a `ClassMetadata` read into a [`ClassMetadataObject`].
/// `ClassMetadata` and `AttributeMetadata` are exported from their
/// `__serialize()` arrays (they have no `__unserialize()`).
pub fn register_exported_classes() {
    static REGISTERED: Once = Once::new();
    REGISTERED.call_once(|| {
        register_resolver(Arc::new(|class: &str| {
            let class = METADATA_CLASSES
                .iter()
                .find(|c| c.eq_ignore_ascii_case(class))?;
            let describe: Describe = Arc::new(move |object: &Object| {
                let properties = object
                    .properties()
                    .iter()
                    .filter_map(|(key, value)| {
                        let bytes = key.bytes();
                        let (scope, name) = unmangle(class, &bytes);
                        (!is_default(class, name, value))
                            .then(|| Property::new(scope, Key::from_bytes(name), value.clone()))
                    })
                    .collect();
                Some(State::Properties {
                    properties,
                    wakeup: false,
                })
            });
            let build: Build = Arc::new(move |restored: Restored| build(class, restored));
            Some((describe, build))
        }));
    });
}

/// The object `deepclone_from_array()` makes of a payload's properties.
fn build(class: &str, restored: Restored) -> Result<Object, ExportError> {
    let plain = class.eq_ignore_ascii_case(CLASS_METADATA)
        || class.eq_ignore_ascii_case(ATTRIBUTE_METADATA);
    let mut properties = PhpArray::new();
    match restored {
        Restored::Unserialize(array) => properties = array,
        Restored::Properties(list) => {
            for property in list {
                let name = property.name.bytes();
                let key = if plain {
                    property.name
                } else {
                    mangle(&property.scope, &name)
                };
                properties.insert(key, property.value);
            }
        }
    }
    let object: Object = Arc::new(GenericObject::new(class, properties));
    if !class.eq_ignore_ascii_case(CLASS_METADATA) {
        return Ok(object);
    }
    let metadata =
        class_metadata_of(&Value::Object(object)).map_err(|e| ExportError(e.to_string()))?;
    Ok(Arc::new(ClassMetadataObject(metadata)))
}

impl PhpObject for SerializerCacheWarmer {
    fn class(&self) -> &str {
        SERIALIZER_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            SERIALIZER_CACHE_WARMER,
            ABSTRACT_PHP_FILE_CACHE_WARMER,
            CACHE_WARMER_INTERFACE,
            WARMABLE_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "warmUp", "isOptional"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let string = |value: &Value| {
            value
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned())
        };
        Some(match name.to_ascii_lowercase().as_str() {
            "warmup" => {
                let cache_dir = arguments.first().and_then(string).unwrap_or_default();
                let build_dir = arguments.get(1).filter(|v| !v.is_null()).and_then(string);
                self.warm_up(&cache_dir, build_dir.as_deref())
            }
            "isoptional" => Ok(Value::Bool(Self::is_optional())),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use php_value::{PhpArray, Value};
    use symfony_dependency_injection::class_metadata::ClassRegistry;

    use super::SERIALIZER_CACHE_WARMER;

    #[test]
    fn the_constructor_makes_an_optional_warmer_that_needs_no_build_directory() {
        let mut registry = ClassRegistry::new();
        super::super::register_classes(&mut registry);
        let mut arguments = PhpArray::new();
        arguments.insert(0, Value::Array(PhpArray::new()));
        arguments.insert(1, Value::from("/tmp/serializer.php"));
        let warmer = registry
            .class(SERIALIZER_CACHE_WARMER)
            .and_then(|c| c.constructor.clone())
            .map(|c| c.call(&arguments))
            .and_then(Result::ok)
            .unwrap_or_default();
        let Some(object) = warmer.as_object() else {
            panic!("no warmer");
        };
        assert_eq!(
            Some(Ok(Value::Bool(true))),
            object.call_method("isOptional", &[])
        );
        assert_eq!(
            Some(Ok(Value::Array(PhpArray::new()))),
            object.call_method("warmUp", &[Value::from("/tmp/cache")])
        );
    }
}
