//! The class metadata a container creates the system cache pools from:
//! `AbstractAdapter::createSystemCache()` (the factory of `FrameworkBundle`'s
//! `cache.adapter.system`) and `new PhpFilesAdapter(...)`, giving a
//! [`PhpFilesAdapterObject`], `new ArrayAdapter(...)`, `new
//! FilesystemAdapter(...)` (with a [`MarshallerObject`] from `new
//! DefaultMarshaller(...)`), giving a [`FilesystemAdapterObject`],
//! `new TagAwareAdapter(...)`, giving a [`TagAwareAdapterObject`], and
//! `PhpArrayAdapter::create($file, $fallbackPool)` (the factory of
//! `validator.mapping.cache.adapter`), giving a [`PhpArrayAdapterObject`]
//! over one of those pools. A logger argument is a container object:
//! the pool logs through its `log()` method.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_cache_contracts::TagAwareCacheInterface;
use symfony_dependency_injection::bundle_support::service::add_interfaces;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};

use crate::abstract_adapter::{self, AbstractAdapter, ObjectLogger};
use crate::adapter::{AdapterInterface, AdapterObject, SharedAdapter};
use crate::array_adapter::{ArrayAdapter, ArrayAdapterObject};
use crate::cache_item::CacheItem;
use crate::chain_adapter::{ChainAdapter, ChainAdapterObject};
use crate::exception::Exception;
use crate::filesystem_adapter::{self, FilesystemAdapter, FilesystemAdapterObject};
use crate::filesystem_tag_aware_adapter::{
    self, FilesystemTagAwareAdapter, FilesystemTagAwareAdapterObject,
};
use crate::marshaller::{
    DEFAULT_MARSHALLER, DefaultMarshaller, MARSHALLER_INTERFACE, MarshallerObject,
};
use crate::null_adapter::{NullAdapter, NullAdapterObject};
use crate::php_array_adapter::{PhpArrayAdapter, PhpArrayAdapterObject};
use crate::php_files_adapter::{self, PhpFilesAdapter, PhpFilesAdapterObject};
use crate::tag_aware_adapter::{TagAwareAdapter, TagAwareAdapterObject};

pub(super) fn argument(arguments: &PhpArray, i: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(i))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

pub(super) fn string_argument(arguments: &PhpArray, i: i64, name: &str, default: &[u8]) -> Vec<u8> {
    argument(arguments, i, name)
        .filter(|v| !v.is_null())
        .and_then(|v| v.to_php_string())
        .map_or_else(|| default.to_vec(), |s| s.as_bytes().to_vec())
}

pub(super) fn int_argument(arguments: &PhpArray, i: i64, name: &str) -> i64 {
    argument(arguments, i, name).map_or(0, |v| php2rs_compatibility_tools::value::ops::to_int(&v))
}

pub(super) fn error(e: &psr_cache::Throwable) -> Error {
    match Exception::of(&**e) {
        Some(e) => Error::new(ErrorKind::Other(e.class().to_owned()), e.message.clone()),
        None => Error::logic(e.to_string()),
    }
}

/// `ParameterNormalizer::normalizeDuration($duration)`.
fn normalize_duration(arguments: &PhpArray) -> Result<Value, Error> {
    let duration = argument(arguments, 0, "duration")
        .and_then(|v| v.to_php_string())
        .unwrap_or_default();
    crate::parameter_normalizer::normalize_duration(&duration)
        .map(Value::Int)
        .map_err(|message| {
            Error::new(
                ErrorKind::Other("InvalidArgumentException".to_owned()),
                message,
            )
        })
}

fn object(adapter: PhpFilesAdapter) -> Value {
    Value::new_object(PhpFilesAdapterObject(Arc::new(adapter)))
}

/// `AbstractAdapter::createSystemCache(string $namespace, int
/// $defaultLifetime, string $version, string $directory,
/// ?LoggerInterface $logger = null)`.
fn create_system_cache(arguments: &PhpArray) -> Result<Value> {
    let logger = match argument(arguments, 4, "logger") {
        Some(Value::Object(logger)) => {
            Some(Arc::new(ObjectLogger(logger)) as Arc<dyn LoggerInterface>)
        }
        _ => None,
    };
    let adapter = AbstractAdapter::create_system_cache(
        &string_argument(arguments, 0, "namespace", b""),
        int_argument(arguments, 1, "defaultLifetime"),
        &string_argument(arguments, 2, "version", b""),
        &string_argument(arguments, 3, "directory", b""),
        logger,
    )
    .map_err(|e| error(&e))?;
    Ok(object(adapter))
}

/// `new PhpFilesAdapter(string $namespace = '', int $defaultLifetime = 0,
/// ?string $directory = null, bool $appendOnly = false)`.
fn new_php_files_adapter(arguments: &PhpArray) -> Result<Value> {
    let directory = string_argument(arguments, 2, "directory", b"");
    let adapter = PhpFilesAdapter::create(
        &string_argument(arguments, 0, "namespace", b""),
        int_argument(arguments, 1, "defaultLifetime"),
        Some(&directory),
        argument(arguments, 3, "appendOnly").is_some_and(|v| v.is_truthy()),
    )
    .map_err(|e| error(&e))?;
    Ok(object(adapter))
}

/// `new FilesystemAdapter(string $namespace = '', int $defaultLifetime =
/// 0, ?string $directory = null, ?MarshallerInterface $marshaller =
/// null)`: a marshaller made here, else the default one.
fn new_filesystem_adapter(arguments: &PhpArray) -> Result<Value> {
    let marshaller = argument(arguments, 3, "marshaller").and_then(|value| {
        value
            .as_object()?
            .downcast_ref::<MarshallerObject>()
            .map(|m| Arc::clone(&m.0))
    });
    let directory = argument(arguments, 2, "directory")
        .filter(|v| !v.is_null())
        .and_then(|v| v.to_php_string())
        .map(|s| s.as_bytes().to_vec());
    let adapter = FilesystemAdapter::create(
        &string_argument(arguments, 0, "namespace", b""),
        int_argument(arguments, 1, "defaultLifetime"),
        directory.as_deref(),
        marshaller,
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(FilesystemAdapterObject(Arc::new(
        adapter,
    ))))
}

/// `new FilesystemTagAwareAdapter(string $namespace = '', int
/// $defaultLifetime = 0, ?string $directory = null, ?MarshallerInterface
/// $marshaller = null)`: a marshaller made here, else the default one.
fn new_filesystem_tag_aware_adapter(arguments: &PhpArray) -> Result<Value> {
    let marshaller = argument(arguments, 3, "marshaller").and_then(|value| {
        value
            .as_object()?
            .downcast_ref::<MarshallerObject>()
            .map(|m| Arc::clone(&m.0))
    });
    let directory = argument(arguments, 2, "directory")
        .filter(|v| !v.is_null())
        .and_then(|v| v.to_php_string())
        .map(|s| s.as_bytes().to_vec());
    let adapter = FilesystemTagAwareAdapter::create(
        &string_argument(arguments, 0, "namespace", b""),
        int_argument(arguments, 1, "defaultLifetime"),
        directory.as_deref(),
        marshaller,
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(FilesystemTagAwareAdapterObject(
        Arc::new(adapter),
    )))
}

/// `new TagAwareAdapter(AdapterInterface $itemsPool, ?AdapterInterface
/// $tagsPool = null, float $knownTagVersionsTtl = 0.15)`: each pool one
/// made here.
fn new_tag_aware_adapter(arguments: &PhpArray) -> Result<Value> {
    let pool_argument = |value: &Value| {
        pool_of(value).ok_or_else(|| {
            Error::logic(format!(
                "A pool of type \"{}\" is not ported: TagAwareAdapter takes the pools this crate makes.",
                value.debug_type()
            ))
        })
    };
    let pool = argument(arguments, 0, "itemsPool").unwrap_or_default();
    let items = pool_argument(&pool)?;
    let tags = argument(arguments, 1, "tagsPool").filter(|v| !v.is_null());
    let tags_pool = tags.as_ref().map(pool_argument).transpose()?;
    let ttl = argument(arguments, 2, "knownTagVersionsTtl")
        .filter(|v| !v.is_null())
        .map(|v| php2rs_compatibility_tools::value::ops::to_float(&v));
    let adapter = TagAwareAdapter::new(items, tags_pool, ttl);
    Ok(Value::new_object(TagAwareAdapterObject {
        adapter: Arc::new(adapter),
        tags: tags.unwrap_or_else(|| pool.clone()),
        pool,
    }))
}

/// `new NullAdapter()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a constructor implementation returns a Result"
)]
fn new_null_adapter(_arguments: &PhpArray) -> Result<Value> {
    Ok(Value::new_object(NullAdapterObject))
}

/// `new ChainAdapter(array $adapters, int $defaultLifetime = 0)`: each
/// adapter a pool made here (a pool of another class is not ported).
fn new_chain_adapter(arguments: &PhpArray) -> Result<Value> {
    let adapters = match argument(arguments, 0, "adapters") {
        Some(Value::Array(adapters)) => adapters,
        _ => PhpArray::new(),
    };
    let mut pools = Vec::new();
    for adapter in adapters.values() {
        let Some(pool) = pool_of(adapter) else {
            return Err(Error::logic(format!(
                "An adapter of type \"{}\" is not ported: ChainAdapter takes the pools this crate makes.",
                adapter.debug_type()
            )));
        };
        pools.push(pool);
    }
    let adapter = ChainAdapter::new(pools, int_argument(arguments, 1, "defaultLifetime"))
        .map_err(|e| error(&e))?;
    Ok(Value::new_object(ChainAdapterObject(Arc::new(adapter))))
}

/// `new DefaultMarshaller(?bool $useIgbinarySerialize = null, bool
/// $throwOnSerializationFailure = false)`.
fn new_default_marshaller(arguments: &PhpArray) -> Result<Value> {
    let use_igbinary = argument(arguments, 0, "useIgbinarySerialize")
        .filter(|v| !v.is_null())
        .map(|v| v.is_truthy());
    let marshaller = DefaultMarshaller::new(
        use_igbinary,
        argument(arguments, 1, "throwOnSerializationFailure").is_some_and(|v| v.is_truthy()),
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(MarshallerObject(Arc::new(marshaller))))
}

/// `new ArrayAdapter(int $defaultLifetime = 0, bool $storeSerialized =
/// true, float $maxLifetime = 0, int $maxItems = 0, ?ClockInterface $clock
/// = null)`; a clock service is not ported.
fn new_array_adapter(arguments: &PhpArray) -> Result<Value> {
    if argument(arguments, 4, "clock").is_some_and(|clock| !clock.is_null()) {
        return Err(Error::logic(
            "A clock service is not ported: ArrayAdapter takes only null.",
        ));
    }
    let adapter = ArrayAdapter::with_options(
        int_argument(arguments, 0, "defaultLifetime"),
        argument(arguments, 1, "storeSerialized").is_none_or(|v| v.is_truthy()),
        argument(arguments, 2, "maxLifetime").map_or(0.0, |v| {
            php2rs_compatibility_tools::value::ops::to_float(&v)
        }),
        int_argument(arguments, 3, "maxItems"),
        None,
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(ArrayAdapterObject(adapter)))
}

/// The pool a container value is: a `PhpFilesAdapter`, an `ArrayAdapter`,
/// a `FilesystemAdapter`, a `FilesystemTagAwareAdapter`, a `ChainAdapter`, a
/// `TagAwareAdapter`,
/// a `NullAdapter`, a `RedisAdapter` (feature `redis`), a `PdoAdapter`
/// (feature `pdo`) or a
/// `PhpArrayAdapter` made here, or an application's [`AdapterObject`].
pub fn pool_of(value: &Value) -> Option<Arc<dyn AdapterInterface>> {
    #[cfg(feature = "data-collector")]
    if let Some(pool) = super::data_collector_services::traceable_pool_of(value) {
        return Some(pool);
    }
    let object = value.as_object()?;
    if let Some(pool) = object.downcast_ref::<AdapterObject>() {
        return Some(pool.0.clone());
    }
    if let Some(pool) = object.downcast_ref::<PhpFilesAdapterObject>() {
        return Some(pool.0.clone());
    }
    if let Some(pool) = object.downcast_ref::<ArrayAdapterObject>() {
        return Some(Arc::new(pool.0.clone()));
    }
    if let Some(pool) = object.downcast_ref::<FilesystemAdapterObject>() {
        return Some(pool.0.clone());
    }
    if let Some(pool) = object.downcast_ref::<FilesystemTagAwareAdapterObject>() {
        return Some(pool.0.clone());
    }
    if let Some(pool) = object.downcast_ref::<ChainAdapterObject>() {
        return Some(pool.0.clone());
    }
    if let Some(pool) = object.downcast_ref::<TagAwareAdapterObject>() {
        return Some(pool.adapter.clone());
    }
    #[cfg(feature = "doctrine-dbal")]
    if let Some(pool) = super::doctrine_dbal_services::dbal_pool_of(object) {
        return Some(pool);
    }
    #[cfg(feature = "pdo")]
    if let Some(pool) = super::pdo_services::pdo_pool_of(object) {
        return Some(pool);
    }
    #[cfg(feature = "redis")]
    if let Some(pool) = super::redis_services::redis_pool_of(object) {
        return Some(pool);
    }
    if let Some(pool) = super::pool_services::other_pool_of(object) {
        return Some(pool);
    }
    if object.downcast_ref::<NullAdapterObject>().is_some() {
        return Some(Arc::new(NullAdapter::new()));
    }
    object
        .downcast_ref::<PhpArrayAdapterObject>()
        .map(|pool| pool.0.clone() as Arc<dyn AdapterInterface>)
}

/// A pool of `TagAwareCacheInterface`.
pub type TagAwarePool = dyn TagAwareCacheInterface<Item = CacheItem>;

/// The `TagAwareCacheInterface` a container value is: a
/// `TagAwareAdapter`, a `FilesystemTagAwareAdapter` or a `NullAdapter`,
/// one of the pools of [`pool_services`](super::pool_services) or a
/// recorder (`TraceableTagAwareAdapter`).
pub fn tag_aware_pool_of(value: &Value) -> Option<Arc<TagAwarePool>> {
    #[cfg(feature = "data-collector")]
    if let Some(pool) = super::data_collector_services::traceable_tag_aware_pool_of(value) {
        return Some(pool);
    }
    let object = value.as_object()?;
    if let Some(pool) = object.downcast_ref::<TagAwareAdapterObject>() {
        return Some(pool.adapter.clone());
    }
    if let Some(pool) = object.downcast_ref::<FilesystemTagAwareAdapterObject>() {
        return Some(pool.0.clone());
    }
    if let Some(pool) = super::pool_services::other_tag_aware_pool_of(object) {
        return Some(pool);
    }
    object
        .downcast_ref::<NullAdapterObject>()
        .map(|_| Arc::new(NullAdapter::new()) as Arc<TagAwarePool>)
}

/// `PhpArrayAdapter::create(string $file, CacheItemPoolInterface
/// $fallbackPool)`; a fallback pool of another class (which upstream wraps
/// in a `ProxyAdapter`) is not ported.
fn create_php_array_adapter(arguments: &PhpArray) -> Result<Value> {
    let fallback = argument(arguments, 1, "fallbackPool").unwrap_or_default();
    let Some(pool) = pool_of(&fallback) else {
        return Err(Error::logic(format!(
            "A fallback pool of type \"{}\" is not ported: PhpArrayAdapter::create() takes a PhpFilesAdapter, an ArrayAdapter or a PhpArrayAdapter.",
            fallback.debug_type()
        )));
    };
    let adapter = PhpArrayAdapter::create(
        string_argument(arguments, 0, "file", b""),
        SharedAdapter(pool),
    );
    Ok(Value::new_object(PhpArrayAdapterObject(Arc::new(adapter))))
}

/// `AbstractTagAwareAdapter::class`.
pub(super) const ABSTRACT_TAG_AWARE_ADAPTER: &str =
    "Symfony\\Component\\Cache\\Adapter\\AbstractTagAwareAdapter";

/// Gives `class` the constructor `new`; the class is the registry's
/// metadata (recorded from PHP) if it has some, else a class with
/// `parent` and `interfaces`.
pub(super) fn add_constructor(
    registry: &mut ClassRegistry,
    class: &str,
    parent: Option<&str>,
    interfaces: &[&str],
    new: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(
            || {
                let metadata = ClassMetadata::class(class).with_interfaces(interfaces);
                match parent {
                    Some(parent) => metadata.with_parent(parent),
                    None => metadata,
                }
            },
            |c| (*c).clone(),
        )
        .with_constructor(new);
    registry.add_class(metadata);
}

/// `metadata` with the static method `name` implemented by
/// `implementation`: the recorded method if there is one, else a public
/// one returning `return_type`.
pub(super) fn with_static_method(
    mut metadata: ClassMetadata,
    name: &str,
    return_type: &str,
    implementation: fn(&PhpArray) -> Result<Value>,
) -> ClassMetadata {
    let method = MethodMetadata::public(name)
        .with_static(true)
        .with_return_type(return_type)
        .with_implementation(implementation);
    match metadata
        .methods
        .iter_mut()
        .find(|m| m.name.eq_ignore_ascii_case(name))
    {
        Some(recorded) => recorded.implementation = method.implementation,
        None => metadata.methods.push(method),
    }
    metadata
}

/// The interfaces of the pools: from this package and those it requires.
const INTERFACES: &[&str] = &[
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
    "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
    "Psr\\Log\\LoggerAwareInterface",
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface",
    "Symfony\\Component\\Cache\\PruneableInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
];

/// The interfaces that `AbstractTagAwareAdapter` and `TagAwareAdapter`
/// both name: `CachePoolPass` finds a natively tag-aware pool by them.
const TAG_AWARE_ADAPTER_INTERFACES: &[&str] = &[
    "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface",
    "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Psr\\Log\\LoggerAwareInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
];

/// Registers `AbstractAdapter::createSystemCache()`,
/// `PhpArrayAdapter::create()` and the constructors of `PhpFilesAdapter`,
/// `ArrayAdapter`, `FilesystemAdapter`, `FilesystemTagAwareAdapter`,
/// `NullAdapter`, `ChainAdapter`, `TagAwareAdapter` and `DefaultMarshaller`; the metadata the registry already has (recorded from PHP)
/// is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_interfaces(registry, INTERFACES);
    #[cfg(feature = "data-collector")]
    super::data_collector_services::register_classes(registry);
    let abstract_adapter = registry.class(abstract_adapter::CLASS).map_or_else(
        || ClassMetadata::class(abstract_adapter::CLASS).with_abstract(true),
        |c| (*c).clone(),
    );
    registry.add_class(with_static_method(
        abstract_adapter,
        "createSystemCache",
        "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
        create_system_cache,
    ));
    let normalizer = registry
        .class(crate::parameter_normalizer::CLASS)
        .map_or_else(
            || ClassMetadata::class(crate::parameter_normalizer::CLASS),
            |c| (*c).clone(),
        );
    registry.add_class(with_static_method(
        normalizer,
        "normalizeDuration",
        "int",
        normalize_duration,
    ));

    add_constructor(
        registry,
        php_files_adapter::CLASS,
        Some(abstract_adapter::CLASS),
        &[super::PRUNEABLE_INTERFACE],
        new_php_files_adapter,
    );
    add_constructor(registry, ArrayAdapter::CLASS, None, &[], new_array_adapter);
    add_constructor(
        registry,
        filesystem_adapter::CLASS,
        Some(abstract_adapter::CLASS),
        &[super::PRUNEABLE_INTERFACE],
        new_filesystem_adapter,
    );
    add_constructor(
        registry,
        filesystem_tag_aware_adapter::CLASS,
        Some(ABSTRACT_TAG_AWARE_ADAPTER),
        &[super::PRUNEABLE_INTERFACE],
        new_filesystem_tag_aware_adapter,
    );
    add_constructor(
        registry,
        TagAwareAdapter::CLASS,
        None,
        &[TAG_AWARE_ADAPTER_INTERFACES, &[super::PRUNEABLE_INTERFACE]].concat(),
        new_tag_aware_adapter,
    );
    add_constructor(registry, NullAdapter::CLASS, None, &[], new_null_adapter);
    add_constructor(
        registry,
        ChainAdapter::CLASS,
        None,
        &[super::PRUNEABLE_INTERFACE],
        new_chain_adapter,
    );
    add_interfaces(registry, &[MARSHALLER_INTERFACE]);
    add_constructor(
        registry,
        DEFAULT_MARSHALLER,
        None,
        &[MARSHALLER_INTERFACE],
        new_default_marshaller,
    );

    let class = PhpArrayAdapter::<SharedAdapter>::CLASS;
    let php_array = registry.class(class).map_or_else(
        || {
            ClassMetadata::class(class).with_interfaces(&[
                "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
                "Symfony\\Contracts\\Cache\\CacheInterface",
                super::PRUNEABLE_INTERFACE,
                "Symfony\\Component\\Cache\\ResettableInterface",
            ])
        },
        |c| (*c).clone(),
    );
    registry.add_class(with_static_method(
        php_array,
        "create",
        "Psr\\Cache\\CacheItemPoolInterface",
        create_php_array_adapter,
    ));

    register_parents(registry);
    register_connections(registry);
    symfony_http_kernel::cache_clearer::register_classes(registry);
    crate::cache_warmer::cache_pool_clearer_cache_warmer::register_classes(registry);
    crate::cache_warmer::serialize_controller_result_cache_warmer::register_classes(registry);
    crate::command::register_classes(registry);
}

/// The pools over a connection, as far as they are built, and the
/// factories of a pool from its DSN.
fn register_connections(registry: &mut ClassRegistry) {
    #[cfg(feature = "doctrine-dbal")]
    super::doctrine_dbal_services::register_classes(registry, |_| None);
    #[cfg(feature = "redis")]
    super::redis_services::register_classes(registry);
    #[cfg(feature = "pdo")]
    super::pdo_services::register_classes(registry);
    super::pool_services::register_classes(registry);
    super::connection_services::register_classes(registry);
}

/// The parents and interfaces [`register_classes`] names, unless
/// recorded.
fn register_parents(registry: &mut ClassRegistry) {
    for interface in [
        super::PRUNEABLE_INTERFACE,
        "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    ] {
        if registry.class(interface).is_none() {
            registry.add_class(ClassMetadata::interface(interface));
        }
    }
    if registry.class(ABSTRACT_TAG_AWARE_ADAPTER).is_none() {
        registry.add_class(
            ClassMetadata::class(ABSTRACT_TAG_AWARE_ADAPTER)
                .with_abstract(true)
                .with_interfaces(TAG_AWARE_ADAPTER_INTERFACES),
        );
    }
}
