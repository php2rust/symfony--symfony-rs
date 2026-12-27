//! Port of Symfony\Bundle\FrameworkBundle\CacheWarmer\ValidatorCacheWarmer.php:
//! warms up the validator metadata of the classes the builder's XML,
//! YAML and attribute loaders map, in the PHP file of a
//! `PhpArrayAdapter`. The `validator.mapping.cache_warmer` service is
//! created with the other cache warmers and is optional.
//!
//! The metadata objects are exported as `serialize()` sees them: their
//! `__serialize()` arrays, each property in the scope of the class that
//! declares it ([`register_exported_classes`]). A constraint's
//! properties are taken to be public (PHP gives a property its
//! declaring class as scope when it is not public).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle CacheWarmer/ValidatorCacheWarmer.php

use std::sync::{Arc, Once};

use php_value::object::GenericObject;
use php_value::value::{Object, PhpObject, Thrown};
use php_value::{PhpArray, Value};
use symfony_cache::ArrayAdapter;
use symfony_cache::cache_warmer::abstract_php_file_cache_warmer;
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};
use symfony_validator::constraints::arguments::is_constraint_class;
use symfony_validator::dependency_injection::validator_services::ValidatorBuilderObject;
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::mapping::factory::lazy_loading_metadata_factory::LazyLoadingMetadataFactory;
use symfony_validator::mapping::factory::metadata_cache::ClassMetadataObject;
use symfony_validator::mapping::loader::{LoaderChain, LoaderInterface};
use symfony_validator::mapping::serialization::{
    CLASS_METADATA, GETTER_METADATA, PROPERTY_METADATA,
};
use symfony_var_exporter::Error as ExportError;
use symfony_var_exporter::deep_clone::{
    Build, Describe, Property, Restored, State, register_resolver,
};

/// `ValidatorCacheWarmer::class`.
pub const VALIDATOR_CACHE_WARMER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\ValidatorCacheWarmer";

const ABSTRACT_PHP_FILE_CACHE_WARMER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\AbstractPhpFileCacheWarmer";

/// `ValidatorCacheWarmer`: the builder (`validator.builder`) and the PHP
/// file of the metadata cache.
#[derive(Debug)]
pub struct ValidatorCacheWarmer {
    validator_builder: Value,
    php_array_file: String,
}

impl ValidatorCacheWarmer {
    /// `new ValidatorCacheWarmer($validatorBuilder, $phpArrayFile)`.
    pub const fn new(validator_builder: Value, php_array_file: String) -> Self {
        Self {
            validator_builder,
            php_array_file,
        }
    }

    /// The `validator.builder` the warmer reads the loaders of.
    pub const fn validator_builder(&self) -> &Value {
        &self.validator_builder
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
    /// A builder that is not a `ValidatorBuilder`, what loading the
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

    /// `doWarmUp($cacheDir, $arrayAdapter, $buildDir)`.
    fn do_warm_up(
        &self,
        array_adapter: &ArrayAdapter,
        build_dir: Option<&str>,
    ) -> Result<bool, Thrown> {
        if build_dir.is_none_or(|dir| dir.is_empty() || dir == "0") {
            return Ok(false);
        }

        let loaders = ValidatorBuilderObject::loaders_of(&self.validator_builder).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "{VALIDATOR_CACHE_WARMER}::__construct(): Argument #1 ($validatorBuilder) must be of type Symfony\\Component\\Validator\\ValidatorBuilder, {} given",
                    self.validator_builder.debug_type()
                ),
                0,
            )
        })?;
        let metadata_factory = LazyLoadingMetadataFactory::with_cache(
            Some(Arc::new(LoaderChain::new(loaders.clone()))),
            Some(Arc::new(array_adapter.clone())),
        );

        for loader in extract_supported_loaders(&loaders) {
            let mapped_classes = loader
                .mapped_classes()
                .unwrap_or_else(|| Ok(Vec::new()))
                .map_err(|e| e.to_thrown())?;
            for mapped_class in mapped_classes {
                let class = Value::from(mapped_class.as_str());
                if metadata_factory.has_metadata_for(&class)
                    && let Err(e) = metadata_factory.get_metadata_for(&class)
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

const GENERIC_METADATA: &str = "Symfony\\Component\\Validator\\Mapping\\GenericMetadata";
const MEMBER_METADATA: &str = "Symfony\\Component\\Validator\\Mapping\\MemberMetadata";
const STD_CLASS: &str = "stdClass";

/// The properties `ClassMetadata` declares (all private).
const CLASS_METADATA_PROPERTIES: [&str; 11] = [
    "name",
    "defaultGroup",
    "members",
    "properties",
    "getters",
    "groupSequence",
    "groupSequenceProvider",
    "groupProvider",
    "cascadingStrategy",
    "traversalStrategy",
    "reflClass",
];
/// The properties `MemberMetadata` declares (all private).
const MEMBER_METADATA_PROPERTIES: [&str; 4] = ["class", "name", "property", "reflMember"];
/// The properties `GenericMetadata` declares (all private).
const GENERIC_METADATA_PROPERTIES: [&str; 5] = [
    "constraints",
    "constraintsByGroup",
    "cascadingStrategy",
    "traversalStrategy",
    "autoMappingStrategy",
];

/// The scope of a property of a `__serialize()` array, as
/// `deepclone_to_array()` finds it: the first class from the object's own
/// up that declares it when it is not public, else `stdClass`.
fn scope(class: &str, name: &str) -> &'static str {
    let declares = |properties: &[&str]| properties.contains(&name);
    if class.eq_ignore_ascii_case(CLASS_METADATA) {
        if declares(&CLASS_METADATA_PROPERTIES) {
            return CLASS_METADATA;
        }
    } else if (class.eq_ignore_ascii_case(PROPERTY_METADATA)
        || class.eq_ignore_ascii_case(GETTER_METADATA))
        && declares(&MEMBER_METADATA_PROPERTIES)
    {
        return MEMBER_METADATA;
    }
    if !is_constraint_class(class) && declares(&GENERIC_METADATA_PROPERTIES) {
        return GENERIC_METADATA;
    }
    STD_CLASS
}

/// How `symfony-var-exporter` exports the validator's metadata objects
/// (`ClassMetadata`, `PropertyMetadata`, `GetterMetadata`) and
/// constraints, and builds them back: the objects `unserialize()` would
/// make, a `ClassMetadata` read into a [`ClassMetadataObject`].
pub fn register_exported_classes() {
    static REGISTERED: Once = Once::new();
    REGISTERED.call_once(|| {
        register_resolver(Arc::new(|class: &str| {
            let known = [CLASS_METADATA, PROPERTY_METADATA, GETTER_METADATA]
                .iter()
                .any(|c| c.eq_ignore_ascii_case(class))
                || is_constraint_class(class);
            if !known {
                return None;
            }
            let class = class.to_owned();
            let describe_class = class.clone();
            let describe: Describe = Arc::new(move |object: &Object| {
                let properties = object
                    .properties()
                    .iter()
                    .map(|(name, value)| {
                        let text = String::from_utf8_lossy(&name.bytes()).into_owned();
                        Property::new(scope(&describe_class, &text), name.clone(), value.clone())
                    })
                    .collect();
                Some(State::Properties {
                    properties,
                    wakeup: false,
                })
            });
            let build: Build = Arc::new(move |restored: Restored| build(&class, restored));
            Some((describe, build))
        }));
    });
}

/// The object `deepclone_from_array()` makes of a payload's properties.
fn build(class: &str, restored: Restored) -> Result<Object, ExportError> {
    let mut properties = PhpArray::new();
    match restored {
        Restored::Unserialize(array) => properties = array,
        Restored::Properties(list) => {
            for property in list {
                properties.insert(property.name, property.value);
            }
        }
    }
    let object: Object = Arc::new(GenericObject::new(class, properties));
    if !class.eq_ignore_ascii_case(CLASS_METADATA) {
        return Ok(object);
    }
    let metadata = ClassMetadataObject::metadata_of(&Value::Object(object))
        .map_err(|e| ExportError(e.to_string()))?;
    Ok(Arc::new(ClassMetadataObject(metadata)))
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

impl PhpObject for ValidatorCacheWarmer {
    fn class(&self) -> &str {
        VALIDATOR_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            VALIDATOR_CACHE_WARMER,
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
