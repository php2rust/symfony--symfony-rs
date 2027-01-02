//! The constructors of the metadata factories that `ObjectMapperBundle`
//! registers, and of the cache warmer.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_cache::adapter::SharedAdapter;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, argument, string_argument, type_error,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;

use super::services::MetadataFactoryObject;
use crate::cache_warmer::{
    OBJECT_MAPPER_CACHE_WARMER, ObjectMapperCacheWarmer, register_exported_mapping,
};
use crate::metadata::reverse_class_object_mapper_metadata_factory::class_map_from_value;
use crate::metadata::{
    CacheClassMetadataFactory, CachePropertyMetadataFactory, CachePropertyNameCollectionFactory,
    ClassMetadataFactoryInterface, EnumMappingMetadataFactory,
    ObjectMapperMetadataFactoryInterface, PropertyMetadataFactoryInterface,
    PropertyNameCollectionFactoryInterface, ReflectionClassMetadataFactory,
    ReflectionPropertyMetadataFactory, ReflectionPropertyNameCollectionFactory,
    SharedClassMetadataFactory, SharedPropertyMetadataFactory, SharedPropertyNameCollectionFactory,
};

macro_rules! class_names {
    ($($(#[$doc:meta])* $visibility:vis $constant:ident = $name:literal;)*) => {
        $(
            $(#[$doc])*
            $visibility const $constant: &str =
                concat!("Symfony\\Component\\ObjectMapper\\Metadata\\", $name);
        )*
    };
}

class_names! {
    CLASS_INTERFACE = "ClassMetadataFactoryInterface";
    NAMES_INTERFACE = "PropertyNameCollectionFactoryInterface";
    PROPERTY_INTERFACE = "PropertyMetadataFactoryInterface";
    MAPPER_FACTORY_INTERFACE = "ObjectMapperMetadataFactoryInterface";
    REFLECTION_CLASS_FACTORY = "ReflectionClassMetadataFactory";
    REFLECTION_NAMES_FACTORY = "ReflectionPropertyNameCollectionFactory";
    REFLECTION_PROPERTY_FACTORY = "ReflectionPropertyMetadataFactory";
    CACHE_CLASS_FACTORY = "CacheClassMetadataFactory";
    CACHE_NAMES_FACTORY = "CachePropertyNameCollectionFactory";
    /// `CachePropertyMetadataFactory::class`.
    pub CACHE_PROPERTY_METADATA_FACTORY = "CachePropertyMetadataFactory";
    /// `SharedClassMetadataFactory::class`.
    pub SHARED_CLASS_METADATA_FACTORY = "SharedClassMetadataFactory";
    /// `SharedPropertyNameCollectionFactory::class`.
    pub SHARED_PROPERTY_NAME_COLLECTION_FACTORY = "SharedPropertyNameCollectionFactory";
    /// `SharedPropertyMetadataFactory::class`.
    pub SHARED_PROPERTY_METADATA_FACTORY = "SharedPropertyMetadataFactory";
}

type ClassFactory = Arc<dyn ClassMetadataFactoryInterface>;
type NamesFactory = Arc<dyn PropertyNameCollectionFactoryInterface>;
type PropertyFactory = Arc<dyn PropertyMetadataFactoryInterface>;

/// The class metadata factory a value holds.
pub fn class_factory_of(value: &Value) -> Option<ClassFactory> {
    Service::<ClassFactory>::of(value).cloned()
}

/// The property name collection factory a value holds.
pub fn names_factory_of(value: &Value) -> Option<NamesFactory> {
    Service::<NamesFactory>::of(value).cloned()
}

/// The property metadata factory a value holds.
pub fn property_factory_of(value: &Value) -> Option<PropertyFactory> {
    Service::<PropertyFactory>::of(value).cloned()
}

/// An argument that must hold what `of` finds.
fn required<T>(
    arguments: &PhpArray,
    class: &str,
    (position, name, interface): (i64, &str, &str),
    of: fn(&Value) -> Option<T>,
) -> DiResult<T> {
    let value = argument(arguments, position, name);
    of(&value).ok_or_else(|| type_error(class, position, name, interface, &value))
}

fn mapper_factory(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> DiResult<Arc<dyn ObjectMapperMetadataFactoryInterface>> {
    let parameter = (position, "metadataFactory", MAPPER_FACTORY_INTERFACE);
    required(arguments, class, parameter, MetadataFactoryObject::of)
}

/// The `$cacheItemPool` argument.
fn pool(arguments: &PhpArray, class: &str) -> DiResult<Arc<SharedAdapter>> {
    register_exported_mapping();
    let parameter = (1, "cacheItemPool", "Psr\\Cache\\CacheItemPoolInterface");
    required(arguments, class, parameter, pool_of).map(|pool| Arc::new(SharedAdapter(pool)))
}

/// The `$key` argument of the shared factories.
fn key(arguments: &PhpArray) -> String {
    string_argument(arguments, 1, "key").unwrap_or_default()
}

/// The property accessor and its two extractors, at `position` and after.
#[cfg(feature = "property-access")]
struct Access {
    accessor: Option<crate::object_mapper::PropertyAccessor>,
    read: Option<Arc<dyn symfony_property_info::PropertyReadInfoExtractor>>,
    write: Option<Arc<dyn symfony_property_info::PropertyWriteInfoExtractor>>,
}

#[cfg(feature = "property-access")]
impl Access {
    fn of(arguments: &PhpArray, class: &str, position: i64) -> DiResult<Self> {
        use symfony_property_access::dependency_injection::PropertyAccessorObject;
        use symfony_property_info::dependency_injection::reflection_extractor_object::ReflectionExtractorObject;

        let accessor = argument(arguments, position, "propertyAccessor");
        let accessor = if accessor.is_null() {
            None
        } else {
            let interface = "?Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface";
            Some(PropertyAccessorObject::of(&accessor).ok_or_else(|| {
                type_error(class, position, "propertyAccessor", interface, &accessor)
            })?)
        };
        let extractor = |offset: i64, name: &str, interface: &str| {
            let value = argument(arguments, position + offset, name);
            if value.is_null() {
                return Ok(None);
            }
            ReflectionExtractorObject::of(&value)
                .map(Some)
                .ok_or_else(|| type_error(class, position + offset, name, interface, &value))
        };
        let read = extractor(
            1,
            "readInfoExtractor",
            "?Symfony\\Component\\PropertyInfo\\PropertyReadInfoExtractorInterface",
        )?;
        let write = extractor(
            2,
            "writeInfoExtractor",
            "?Symfony\\Component\\PropertyInfo\\PropertyWriteInfoExtractorInterface",
        )?;
        Ok(Self {
            accessor: accessor.map(|accessor| accessor as _),
            read: read.map(|extractor| extractor as _),
            write: write.map(|extractor| extractor as _),
        })
    }
}

fn new_property_factory(arguments: &PhpArray) -> DiResult<Value> {
    let class = REFLECTION_PROPERTY_FACTORY;
    let factory = ReflectionPropertyMetadataFactory::new(
        mapper_factory(arguments, class, 0)?,
        required(
            arguments,
            class,
            (1, "classMetadataFactory", CLASS_INTERFACE),
            class_factory_of,
        )?,
    );
    #[cfg(feature = "property-access")]
    let factory = {
        let access = Access::of(arguments, class, 2)?;
        factory.with_property_accessor(access.accessor, access.read, access.write)
    };
    Ok(property_service(class, factory))
}

/// `new EnumMappingMetadataFactory(...)`.
#[cfg_attr(
    not(feature = "property-access"),
    expect(
        clippy::unnecessary_wraps,
        reason = "the property accessor is a feature"
    )
)]
pub fn new_enum_factory(
    inner: Arc<dyn ObjectMapperMetadataFactoryInterface>,
    arguments: &PhpArray,
) -> DiResult<Arc<dyn ObjectMapperMetadataFactoryInterface>> {
    let factory = EnumMappingMetadataFactory::new(inner);
    #[cfg(feature = "property-access")]
    let factory = {
        let class = "Symfony\\Component\\ObjectMapper\\Metadata\\EnumMappingMetadataFactory";
        let access = Access::of(arguments, class, 1)?;
        factory.with_property_accessor(access.accessor.as_ref(), access.read, access.write)
    };
    #[cfg(not(feature = "property-access"))]
    let _ = arguments;
    Ok(Arc::new(factory))
}

fn new_cache_warmer(arguments: &PhpArray) -> DiResult<Value> {
    let class = OBJECT_MAPPER_CACHE_WARMER;
    let warmer = ObjectMapperCacheWarmer::new(
        class_map_from_value(&argument(arguments, 0, "classMap")),
        string_argument(arguments, 1, "phpArrayFile").unwrap_or_default(),
        mapper_factory(arguments, class, 2)?,
    );
    #[cfg(feature = "property-access")]
    let warmer = {
        let access = Access::of(arguments, class, 3)?;
        warmer.with_property_accessor(access.accessor, access.read, access.write)
    };
    Ok(Value::new_object(warmer))
}

fn class_service(class: &str, factory: impl ClassMetadataFactoryInterface + 'static) -> Value {
    let factory: ClassFactory = Arc::new(factory);
    Service::new(class, factory)
        .implementing(&[CLASS_INTERFACE])
        .into_value()
}

fn names_service(
    class: &str,
    factory: impl PropertyNameCollectionFactoryInterface + 'static,
) -> Value {
    let factory: NamesFactory = Arc::new(factory);
    Service::new(class, factory)
        .implementing(&[NAMES_INTERFACE])
        .into_value()
}

fn property_service(
    class: &str,
    factory: impl PropertyMetadataFactoryInterface + 'static,
) -> Value {
    let factory: PropertyFactory = Arc::new(factory);
    Service::new(class, factory)
        .implementing(&[PROPERTY_INTERFACE])
        .into_value()
}

/// Gives `registry` the constructors of the factories and of the cache
/// warmer.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    let class = REFLECTION_CLASS_FACTORY;
    add_class(registry, class, &[CLASS_INTERFACE], move |arguments| {
        let factory = mapper_factory(arguments, class, 0)?;
        Ok(class_service(
            class,
            ReflectionClassMetadataFactory::new(factory),
        ))
    });
    let class = REFLECTION_NAMES_FACTORY;
    add_class(registry, class, &[NAMES_INTERFACE], move |_| {
        Ok(names_service(
            class,
            ReflectionPropertyNameCollectionFactory::new(),
        ))
    });
    let class = REFLECTION_PROPERTY_FACTORY;
    add_class(registry, class, &[PROPERTY_INTERFACE], new_property_factory);

    let class = CACHE_CLASS_FACTORY;
    add_class(registry, class, &[CLASS_INTERFACE], move |arguments| {
        let decorated = (0, "decorated", CLASS_INTERFACE);
        let decorated = required(arguments, class, decorated, class_factory_of)?;
        let factory = CacheClassMetadataFactory::new(decorated, pool(arguments, class)?);
        Ok(class_service(class, factory))
    });
    let class = CACHE_NAMES_FACTORY;
    add_class(registry, class, &[NAMES_INTERFACE], move |arguments| {
        let decorated = (0, "decorated", NAMES_INTERFACE);
        let decorated = required(arguments, class, decorated, names_factory_of)?;
        let factory = CachePropertyNameCollectionFactory::new(decorated, pool(arguments, class)?);
        Ok(names_service(class, factory))
    });
    let class = CACHE_PROPERTY_METADATA_FACTORY;
    add_class(registry, class, &[PROPERTY_INTERFACE], move |arguments| {
        let decorated = (0, "decorated", PROPERTY_INTERFACE);
        let decorated = required(arguments, class, decorated, property_factory_of)?;
        let names = (2, "propertyNameCollectionFactory", NAMES_INTERFACE);
        let names = required(arguments, class, names, names_factory_of)?;
        let factory = CachePropertyMetadataFactory::new(decorated, pool(arguments, class)?, names);
        Ok(property_service(class, factory))
    });

    let class = SHARED_CLASS_METADATA_FACTORY;
    add_class(registry, class, &[CLASS_INTERFACE], move |arguments| {
        let decorated = (0, "decorated", CLASS_INTERFACE);
        let decorated = required(arguments, class, decorated, class_factory_of)?;
        let factory = SharedClassMetadataFactory::new(decorated, key(arguments));
        Ok(class_service(class, factory))
    });
    let class = SHARED_PROPERTY_NAME_COLLECTION_FACTORY;
    add_class(registry, class, &[NAMES_INTERFACE], move |arguments| {
        let decorated = (0, "decorated", NAMES_INTERFACE);
        let decorated = required(arguments, class, decorated, names_factory_of)?;
        let factory = SharedPropertyNameCollectionFactory::new(decorated, key(arguments));
        Ok(names_service(class, factory))
    });
    let class = SHARED_PROPERTY_METADATA_FACTORY;
    add_class(registry, class, &[PROPERTY_INTERFACE], move |arguments| {
        let decorated = (0, "decorated", PROPERTY_INTERFACE);
        let decorated = required(arguments, class, decorated, property_factory_of)?;
        let factory = SharedPropertyMetadataFactory::new(decorated, key(arguments));
        Ok(property_service(class, factory))
    });

    add_class(
        registry,
        OBJECT_MAPPER_CACHE_WARMER,
        &["Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface"],
        new_cache_warmer,
    );
}
