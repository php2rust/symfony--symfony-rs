//! Port of ObjectMapperCacheWarmer.php: computes the metadata of the
//! mapped pairs, in the PHP file of a `PhpArrayAdapter`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper CacheWarmer/ObjectMapperCacheWarmer.php

use std::fmt;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::value::new_object;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use symfony_cache::ArrayAdapter;
use symfony_cache::cache_warmer::abstract_php_file_cache_warmer::{
    self, ABSTRACT_PHP_FILE_CACHE_WARMER,
};
use symfony_var_exporter::VarExporter;
use symfony_var_exporter::deep_clone::{self, Property, Restored, State};

use crate::exception::Result;
use crate::metadata::{
    CacheClassMetadataFactory, CachePropertyMetadataFactory, CachePropertyNameCollectionFactory,
    ClassMetadataFactoryInterface, Mapping, ObjectMapperMetadataFactoryInterface,
    PropertyMetadataFactoryInterface, PropertyNameCollectionFactoryInterface,
    ReflectionClassMetadataFactory, ReflectionPropertyMetadataFactory,
    ReflectionPropertyNameCollectionFactory, mapping,
};
use crate::php;

/// `ObjectMapperCacheWarmer::class`.
pub const OBJECT_MAPPER_CACHE_WARMER: &str =
    "Symfony\\Component\\ObjectMapper\\CacheWarmer\\ObjectMapperCacheWarmer";

const CACHE_WARMER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface";
const WARMABLE_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface";

/// How the warmer's `ReflectionPropertyMetadataFactory` gets its property
/// accessor.
type Configure =
    dyn Fn(ReflectionPropertyMetadataFactory) -> ReflectionPropertyMetadataFactory + Send + Sync;

/// Computes the metadata of the mapped pairs, so that they do not have to
/// be computed at runtime.
pub struct ObjectMapperCacheWarmer {
    class_map: Vec<(String, Vec<String>)>,
    php_array_file: String,
    metadata_factory: Arc<dyn ObjectMapperMetadataFactoryInterface>,
    configure: Box<Configure>,
}

impl fmt::Debug for ObjectMapperCacheWarmer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObjectMapperCacheWarmer")
            .field("class_map", &self.class_map)
            .field("php_array_file", &self.php_array_file)
            .finish_non_exhaustive()
    }
}

impl ObjectMapperCacheWarmer {
    /// `new ObjectMapperCacheWarmer($classMap, $phpArrayFile,
    /// $metadataFactory)`: the target classes by source class.
    pub fn new(
        class_map: Vec<(String, Vec<String>)>,
        php_array_file: impl Into<String>,
        metadata_factory: Arc<dyn ObjectMapperMetadataFactoryInterface>,
    ) -> Self {
        Self {
            class_map,
            php_array_file: php_array_file.into(),
            metadata_factory,
            configure: Box::new(|factory| factory),
        }
    }

    /// The warmer with `$propertyAccessor`, `$readInfoExtractor` and
    /// `$writeInfoExtractor`.
    #[cfg(feature = "property-access")]
    #[must_use]
    pub fn with_property_accessor(
        mut self,
        property_accessor: Option<crate::object_mapper::PropertyAccessor>,
        read_info_extractor: Option<Arc<dyn symfony_property_info::PropertyReadInfoExtractor>>,
        write_info_extractor: Option<Arc<dyn symfony_property_info::PropertyWriteInfoExtractor>>,
    ) -> Self {
        self.configure = Box::new(move |factory| {
            factory.with_property_accessor(
                property_accessor.clone(),
                read_info_extractor.clone(),
                write_info_extractor.clone(),
            )
        });
        self
    }

    /// `warmUp($cacheDir, $buildDir)`: the classes to preload (none).
    ///
    /// # Errors
    ///
    /// What computing the metadata of an existing class throws, and the
    /// adapter's errors.
    pub fn warm_up(
        &self,
        _cache_dir: &str,
        build_dir: Option<&str>,
    ) -> std::result::Result<Vec<String>, Thrown> {
        register_exported_mapping();
        abstract_php_file_cache_warmer::warm_up(&self.php_array_file, |array_adapter| {
            self.do_warm_up(array_adapter, build_dir)
        })
    }

    /// `doWarmUp($cacheDir, $arrayAdapter, $buildDir)`.
    fn do_warm_up(
        &self,
        array_adapter: &ArrayAdapter,
        build_dir: Option<&str>,
    ) -> std::result::Result<bool, Thrown> {
        if build_dir.is_none_or(|dir| dir.is_empty() || dir == "0") {
            return Ok(false);
        }

        let class_factory: Arc<dyn ClassMetadataFactoryInterface> = Arc::new(
            ReflectionClassMetadataFactory::new(Arc::clone(&self.metadata_factory)),
        );
        let names_factory: Arc<dyn PropertyNameCollectionFactoryInterface> =
            Arc::new(ReflectionPropertyNameCollectionFactory::new());
        let property_factory: Arc<dyn PropertyMetadataFactoryInterface> =
            Arc::new((self.configure)(ReflectionPropertyMetadataFactory::new(
                Arc::clone(&self.metadata_factory),
                Arc::clone(&class_factory),
            )));
        let pool = Arc::new(array_adapter.clone());
        let factories = Factories {
            cached_classes: CacheClassMetadataFactory::new(
                Arc::clone(&class_factory),
                pool.clone(),
            ),
            cached_names: CachePropertyNameCollectionFactory::new(
                Arc::clone(&names_factory),
                pool.clone(),
            ),
            cached_properties: CachePropertyMetadataFactory::new(
                Arc::clone(&property_factory),
                pool,
                Arc::clone(&names_factory),
            ),
            classes: class_factory,
            names: names_factory,
            properties: property_factory,
        };

        for (source_class, target_classes) in &self.class_map {
            for target_class in target_classes {
                match factories.compute(source_class, target_class) {
                    Ok(Some(pair)) => factories.store(&pair).map_err(Thrown::from)?,
                    // `ignoreAutoloadException($sourceClass, $e)`
                    Err(e) if php::class_exists(source_class) => return Err(e.into()),
                    Ok(None) | Err(_) => {}
                }
            }
        }

        Ok(true)
    }
}

/// A mapped pair: a source object, a target object and the names of their
/// properties.
struct Pair {
    source: Object,
    target: Object,
    property_names: Vec<String>,
}

/// The metadata factories, and the ones that store what they give.
struct Factories {
    classes: Arc<dyn ClassMetadataFactoryInterface>,
    names: Arc<dyn PropertyNameCollectionFactoryInterface>,
    properties: Arc<dyn PropertyMetadataFactoryInterface>,
    cached_classes: CacheClassMetadataFactory,
    cached_names: CachePropertyNameCollectionFactory,
    cached_properties: CachePropertyMetadataFactory,
}

impl Factories {
    /// The pair, `None` when one of its classes has no object, or when its
    /// metadata cannot be exported.
    fn compute(&self, source_class: &str, target_class: &str) -> Result<Option<Pair>> {
        let Some(source) = instantiate(source_class)? else {
            return Ok(None);
        };
        let Some(target) = instantiate(target_class)? else {
            return Ok(None);
        };

        let class_metadata = self.classes.create(&source, &target)?;
        let mut property_names: Vec<String> = Vec::new();
        for object in [&source, &target] {
            for name in self.names.create(object)?.iter() {
                if !property_names.contains(name) {
                    property_names.push(name.clone());
                }
            }
        }
        let mut metadata = vec![class_metadata.to_value()];
        for property in &property_names {
            let property = self.properties.create(&source, &target, property)?;
            metadata.push(property.to_value());
        }
        if VarExporter::export(&Value::Array(PhpArray::list(metadata))).is_err() {
            return Ok(None);
        }
        Ok(Some(Pair {
            source,
            target,
            property_names,
        }))
    }

    /// Stores the metadata of the pair in the pool.
    fn store(&self, pair: &Pair) -> Result<()> {
        self.cached_classes.create(&pair.source, &pair.target)?;
        self.cached_names.create(&pair.source)?;
        self.cached_names.create(&pair.target)?;
        if let Some(property) = pair.property_names.first() {
            self.cached_properties
                .create(&pair.source, &pair.target, property)?;
        }
        Ok(())
    }
}

/// An object of the class, whose constructor did not run; the first case
/// of an enum; `None` for a class that has no objects.
fn instantiate(class: &str) -> Result<Option<Object>> {
    if let Some(cases) = php::enum_cases(class) {
        return Ok(cases.into_iter().next());
    }
    if !php::class_exists(class) {
        return Err(Thrown::new(
            "ReflectionException",
            format!("Class \"{class}\" does not exist"),
            -1,
        )
        .into());
    }
    if php::class(class).is_some_and(|class| class.is_abstract) {
        return Ok(None);
    }
    Ok(php::new_instance_without_constructor(class).ok())
}

/// Lets the exporter read and build a [`Mapping`], as PHP does by
/// reflection.
pub fn register_exported_mapping() {
    static REGISTERED: Once = Once::new();
    REGISTERED.call_once(|| {
        deep_clone::register_class(
            mapping::CLASS,
            Arc::new(|object: &Object| {
                let properties = object.properties();
                Some(State::Properties {
                    properties: properties
                        .iter()
                        .map(|(name, value)| {
                            Property::new(mapping::CLASS, name.clone(), value.clone())
                        })
                        .collect(),
                    wakeup: false,
                })
            }),
            Arc::new(|restored: Restored| {
                let Restored::Properties(properties) = restored else {
                    return Err(symfony_var_exporter::Error("no properties".to_owned()));
                };
                let at = |name: &str| {
                    properties
                        .iter()
                        .find(|property| property.name == Key::from(name))
                        .map_or_default(|property| property.value.clone())
                };
                let text = |name: &str| {
                    at(name)
                        .as_string()
                        .map(|text| text.to_string_lossy().into_owned())
                };
                Ok(new_object(Mapping::new(
                    text("target").as_deref(),
                    text("source").as_deref(),
                    at("if"),
                    at("transform"),
                    text("targetClass").as_deref(),
                )))
            }),
        );
    });
}

impl PhpObject for ObjectMapperCacheWarmer {
    fn class(&self) -> &str {
        OBJECT_MAPPER_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            OBJECT_MAPPER_CACHE_WARMER,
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

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        abstract_php_file_cache_warmer::call_method(name, arguments, |cache_dir, build_dir| {
            self.warm_up(cache_dir, build_dir)
        })
    }
}
