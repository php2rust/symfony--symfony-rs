//! The other pools as container services: `ProxyAdapter`, `ApcuAdapter`,
//! `MemcachedAdapter`, `MongoDbAdapter`, and the tag-aware
//! `RedisTagAwareAdapter`, `PdoTagAwareAdapter` and
//! `MongoDbTagAwareAdapter`.
//!
//! Each one is a [`PoolObject`]. A connection is what
//! `AbstractAdapter::createConnection()` made here, or a DSN where the
//! class takes one.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::Object;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, Result};

use super::connection_services::marshaller;
#[cfg(any(feature = "mongodb", feature = "pdo", feature = "redis"))]
use super::system_cache::ABSTRACT_TAG_AWARE_ADAPTER;
use super::system_cache::{
    add_constructor, argument, error, int_argument, pool_of, string_argument,
};
use super::{PRUNEABLE_INTERFACE, TagAwarePool};
#[cfg(any(feature = "mongodb", feature = "pdo", feature = "redis"))]
use crate::abstract_adapter::call_object_method;
use crate::abstract_adapter::{
    self, AbstractAdapter, Backend, call_unpruneable_object_method, object_methods,
    unpruneable_object_methods,
};
use crate::adapter::{AdapterInterface, TagAwareAdapterInterface};
use crate::apcu_adapter::{self, ApcuAdapter};
use crate::proxy_adapter::ProxyAdapter;
use crate::{PruneableInterface, ResettableInterface};

/// What each of these pools is an instance of.
const POOL_TYPES: [&str; 6] = [
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];
const LOGGER_AWARE_INTERFACE: &str = "Psr\\Log\\LoggerAwareInterface";
#[cfg(any(feature = "mongodb", feature = "pdo", feature = "redis"))]
const TAG_AWARE_ADAPTER_INTERFACE: &str =
    "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface";
#[cfg(any(feature = "mongodb", feature = "pdo", feature = "redis"))]
const TAG_AWARE_CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\TagAwareCacheInterface";

/// A PHP method call on the pool of a [`PoolObject`]; `None` for a method
/// that it does not have.
type Call = dyn Fn(&str, &[Value]) -> Option<std::result::Result<Value, Thrown>> + Send + Sync;

/// The pool as a tag-aware one.
#[derive(Clone)]
struct TagAware {
    #[cfg_attr(
        not(any(
            feature = "mongodb",
            feature = "pdo",
            feature = "redis",
            feature = "data-collector"
        )),
        expect(dead_code, reason = "only the stores of these features make one")
    )]
    adapter: Arc<dyn TagAwareAdapterInterface>,
    cache: Arc<TagAwarePool>,
}

/// A pool as a container value.
pub struct PoolObject {
    class: &'static str,
    types: Vec<&'static str>,
    methods: Vec<String>,
    pool: Arc<dyn AdapterInterface>,
    tag_aware: Option<TagAware>,
    call: Box<Call>,
}

impl fmt::Debug for PoolObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("PoolObject").field(&self.class).finish()
    }
}

impl PoolObject {
    /// A pool of `AbstractAdapter`.
    fn adapter<B: Backend + 'static>(
        class: &'static str,
        adapter: &Arc<AbstractAdapter<B>>,
    ) -> Self {
        let called = Arc::clone(adapter);
        Self {
            class,
            types: vec![abstract_adapter::CLASS, LOGGER_AWARE_INTERFACE],
            methods: unpruneable_object_methods(),
            pool: Arc::clone(adapter) as Arc<dyn AdapterInterface>,
            tag_aware: None,
            call: Box::new(move |name, arguments| {
                call_unpruneable_object_method(&called, name, arguments)
            }),
        }
    }

    /// A pool of `AbstractAdapter` with `prune()`.
    #[cfg(any(feature = "mongodb", feature = "pdo", feature = "redis"))]
    fn pruneable<B: Backend + PruneableInterface + 'static>(
        class: &'static str,
        adapter: &Arc<AbstractAdapter<B>>,
    ) -> Self {
        let mut object = Self::adapter(class, adapter);
        let called = Arc::clone(adapter);
        object.types.push(PRUNEABLE_INTERFACE);
        object.methods = object_methods();
        object.call = Box::new(move |name, arguments| call_object_method(&called, name, arguments));
        object
    }

    /// A pool of `AbstractTagAwareAdapter`.
    #[cfg(any(feature = "mongodb", feature = "pdo", feature = "redis"))]
    fn tag_aware<B: Backend + PruneableInterface + 'static>(
        class: &'static str,
        adapter: AbstractAdapter<B>,
    ) -> Self
    where
        AbstractAdapter<B>: TagAwareAdapterInterface
            + symfony_cache_contracts::TagAwareCacheInterface<Item = crate::CacheItem>,
    {
        let adapter = Arc::new(adapter);
        let mut object = Self::pruneable(class, &adapter);
        object.types = vec![
            ABSTRACT_TAG_AWARE_ADAPTER,
            LOGGER_AWARE_INTERFACE,
            PRUNEABLE_INTERFACE,
            TAG_AWARE_ADAPTER_INTERFACE,
            TAG_AWARE_CACHE_INTERFACE,
        ];
        object.methods.push("invalidateTags".to_owned());
        let called = Arc::clone(&adapter);
        object.call = Box::new(move |name, arguments| {
            if name.eq_ignore_ascii_case("invalidateTags") {
                let tags: Vec<Vec<u8>> = strings(arguments.first());
                let tags: Vec<&[u8]> = tags.iter().map(Vec::as_slice).collect();
                return Some(
                    TagAwareAdapterInterface::invalidate_tags(&*called, &tags)
                        .map(Value::Bool)
                        .map_err(|e| abstract_adapter::to_thrown(&e)),
                );
            }
            call_object_method(&called, name, arguments)
        });
        object.tag_aware = Some(TagAware {
            adapter: Arc::clone(&adapter) as Arc<dyn TagAwareAdapterInterface>,
            cache: adapter,
        });
        object
    }

    /// A `ProxyAdapter`.
    fn proxy(adapter: ProxyAdapter) -> Self {
        let adapter = Arc::new(adapter);
        let called = Arc::clone(&adapter);
        Self {
            class: ProxyAdapter::CLASS,
            types: vec![PRUNEABLE_INTERFACE],
            methods: object_methods()
                .into_iter()
                .filter(|method| {
                    !["enableVersioning", "setCallbackWrapper", "setLogger"]
                        .contains(&method.as_str())
                })
                .collect(),
            pool: adapter,
            tag_aware: None,
            call: Box::new(move |name, arguments| call_proxy(&called, name, arguments)),
        }
    }
}

/// The strings of an array argument.
fn strings(value: Option<&Value>) -> Vec<Vec<u8>> {
    let string = |value: &Value| {
        value
            .to_php_string()
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
    };
    match value {
        Some(Value::Array(values)) => values.values().map(string).collect(),
        _ => Vec::new(),
    }
}

/// `$proxyAdapter->$name(...$arguments)`.
fn call_proxy(
    adapter: &ProxyAdapter,
    name: &str,
    arguments: &[Value],
) -> Option<std::result::Result<Value, Thrown>> {
    use psr_cache::CacheItemPoolInterface as _;

    let first = || {
        arguments
            .first()
            .and_then(Value::to_php_string)
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
    };
    let done = |result: std::result::Result<bool, psr_cache::Throwable>| {
        result
            .map(Value::Bool)
            .map_err(|e| abstract_adapter::to_thrown(&e))
    };
    Some(match name.to_ascii_lowercase().as_str() {
        "clear" => Ok(Value::Bool(AdapterInterface::clear_prefix(
            adapter,
            &first(),
        ))),
        "commit" => Ok(Value::Bool(adapter.commit())),
        "prune" => Ok(Value::Bool(adapter.prune())),
        "reset" => {
            ResettableInterface::reset(adapter);
            Ok(Value::Null)
        }
        "hasitem" => done(adapter.has_item(&first())),
        "deleteitem" => done(adapter.delete_item(&first())),
        "deleteitems" => {
            let keys = strings(arguments.first());
            let keys: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
            done(adapter.delete_items(&keys))
        }
        _ => return None,
    })
}

impl PhpObject for PoolObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        std::iter::once(&self.class)
            .chain(&self.types)
            .chain(&POOL_TYPES)
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        self.methods.clone()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        (self.call)(name, arguments)
    }
}

/// The pool of a [`PoolObject`].
pub(super) fn other_pool_of(object: &Object) -> Option<Arc<dyn AdapterInterface>> {
    object
        .downcast_ref::<PoolObject>()
        .map(|object| Arc::clone(&object.pool))
}

/// The tag-aware pool of a [`PoolObject`].
pub(super) fn other_tag_aware_pool_of(object: &Object) -> Option<Arc<TagAwarePool>> {
    let object = object.downcast_ref::<PoolObject>()?;
    object
        .tag_aware
        .as_ref()
        .map(|pool| Arc::clone(&pool.cache))
}

/// The `TagAwareAdapterInterface` of a [`PoolObject`].
#[cfg(feature = "data-collector")]
pub(super) fn other_tag_aware_adapter_of(
    object: &Object,
) -> Option<Arc<dyn TagAwareAdapterInterface>> {
    let object = object.downcast_ref::<PoolObject>()?;
    object
        .tag_aware
        .as_ref()
        .map(|pool| Arc::clone(&pool.adapter))
}

/// PHP's `TypeError` for the first argument of `class`'s constructor.
fn type_error(class: &str, name: &str, ty: &str, given: &Value) -> Error {
    symfony_dependency_injection::bundle_support::service::type_error(class, 0, name, ty, given)
}

/// `new ProxyAdapter(CacheItemPoolInterface $pool, string $namespace =
/// '', int $defaultLifetime = 0)`: the pool one made here.
fn new_proxy_adapter(arguments: &PhpArray) -> Result<Value> {
    let given = argument(arguments, 0, "pool").unwrap_or_default();
    let pool = pool_of(&given).ok_or_else(|| {
        type_error(
            ProxyAdapter::CLASS,
            "pool",
            "Psr\\Cache\\CacheItemPoolInterface",
            &given,
        )
    })?;
    let adapter = ProxyAdapter::new(
        pool,
        &string_argument(arguments, 1, "namespace", b""),
        int_argument(arguments, 2, "defaultLifetime"),
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(PoolObject::proxy(adapter)))
}

/// `new ApcuAdapter(string $namespace = '', int $defaultLifetime = 0,
/// ?string $version = null, ?MarshallerInterface $marshaller = null)`.
fn new_apcu_adapter(arguments: &PhpArray) -> Result<Value> {
    let version = argument(arguments, 2, "version")
        .filter(|version| !version.is_null())
        .and_then(|version| version.to_php_string());
    let adapter = ApcuAdapter::create(
        &string_argument(arguments, 0, "namespace", b""),
        int_argument(arguments, 1, "defaultLifetime"),
        version
            .as_ref()
            .map(php2rs_compatibility_tools::value::PhpString::as_bytes),
        marshaller(arguments, 3),
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(PoolObject::adapter(
        apcu_adapter::CLASS,
        &Arc::new(adapter),
    )))
}

#[cfg(feature = "redis")]
mod redis {
    use super::{
        PhpArray, PoolObject, Result, Value, argument, error, int_argument, marshaller,
        string_argument, type_error,
    };
    use crate::dependency_injection::redis_services::RedisConnectionObject;
    use crate::redis_tag_aware_adapter::{self, RedisTagAwareAdapter};

    /// `new RedisTagAwareAdapter($redis, string $namespace = '', int
    /// $defaultLifetime = 0, ?MarshallerInterface $marshaller = null)`.
    pub(super) fn new_tag_aware_adapter(arguments: &PhpArray) -> Result<Value> {
        let class = redis_tag_aware_adapter::CLASS;
        let given = argument(arguments, 0, "redis").unwrap_or_default();
        let connection = given
            .as_object()
            .and_then(|object| object.downcast_ref::<RedisConnectionObject>())
            .map(|connection| connection.0.clone())
            .ok_or_else(|| {
                type_error(
                    class,
                    "redis",
                    "Redis|Relay\\Relay|Relay\\Cluster|RedisArray|RedisCluster|Predis\\ClientInterface",
                    &given,
                )
            })?;
        let adapter = RedisTagAwareAdapter::create(
            connection,
            &string_argument(arguments, 1, "namespace", b""),
            int_argument(arguments, 2, "defaultLifetime"),
            marshaller(arguments, 3),
        )
        .map_err(|e| error(&e))?;
        Ok(Value::new_object(PoolObject::tag_aware(class, adapter)))
    }
}

#[cfg(feature = "memcached")]
mod memcached {
    use super::{
        Arc, PhpArray, PoolObject, Result, Value, argument, error, int_argument, marshaller,
        string_argument, type_error,
    };
    use crate::connection::Connection;
    use crate::dependency_injection::connection_services::ConnectionObject;
    use crate::memcached_adapter::{self, MemcachedAdapter};

    /// `new MemcachedAdapter(\Memcached $client, string $namespace = '',
    /// int $defaultLifetime = 0, ?MarshallerInterface $marshaller =
    /// null)`.
    pub(super) fn new_adapter(arguments: &PhpArray) -> Result<Value> {
        let class = memcached_adapter::CLASS;
        let given = argument(arguments, 0, "client").unwrap_or_default();
        let connection = given
            .as_object()
            .and_then(|object| object.downcast_ref::<ConnectionObject>());
        let Some(Connection::Memcached(client)) = connection.map(|c| &c.0) else {
            return Err(type_error(class, "client", "Memcached", &given));
        };
        let adapter = MemcachedAdapter::create(
            Arc::clone(client),
            &string_argument(arguments, 1, "namespace", b""),
            int_argument(arguments, 2, "defaultLifetime"),
            marshaller(arguments, 3),
        )
        .map_err(|e| error(&e))?;
        Ok(Value::new_object(PoolObject::adapter(
            class,
            &Arc::new(adapter),
        )))
    }
}

#[cfg(feature = "pdo")]
mod pdo {
    use super::{
        PhpArray, PoolObject, Result, Value, argument, error, int_argument, marshaller,
        string_argument, type_error,
    };
    use crate::connection::Connection;
    use crate::dependency_injection::connection_services::ConnectionObject;
    use crate::pdo_adapter::{ConnOrDsn, Options};
    use crate::pdo_tag_aware_adapter::{self, PdoTagAwareAdapter, TagOptions};

    /// `new PdoTagAwareAdapter(\PDO|string $connOrDsn, string $namespace =
    /// '', int $defaultLifetime = 0, array $options = [],
    /// ?MarshallerInterface $marshaller = null)`.
    pub(super) fn new_tag_aware_adapter(arguments: &PhpArray) -> Result<Value> {
        let class = pdo_tag_aware_adapter::CLASS;
        let given = argument(arguments, 0, "connOrDsn").unwrap_or_default();
        let connection = given
            .as_object()
            .and_then(|object| object.downcast_ref::<ConnectionObject>());
        let connection = match (connection.map(|c| &c.0), given.as_string()) {
            (Some(Connection::Pdo(connection)), _) => connection.clone(),
            (_, Some(dsn)) => ConnOrDsn::Dsn(dsn.to_string_lossy().into_owned()),
            _ => return Err(type_error(class, "connOrDsn", "PDO|string", &given)),
        };
        let options = match argument(arguments, 3, "options") {
            Some(Value::Array(options)) => options,
            _ => PhpArray::new(),
        };
        let adapter = PdoTagAwareAdapter::create(
            connection,
            &string_argument(arguments, 1, "namespace", b""),
            int_argument(arguments, 2, "defaultLifetime"),
            Options::from_array(&options),
            TagOptions::from_array(&options),
            marshaller(arguments, 4),
        )
        .map_err(|e| error(&e))?;
        Ok(Value::new_object(PoolObject::tag_aware(class, adapter)))
    }
}

#[cfg(feature = "mongodb")]
mod mongodb {
    use super::{
        Arc, PhpArray, PoolObject, Result, Value, argument, error, int_argument, marshaller,
        string_argument, type_error,
    };
    use crate::cache_item::SharedPsrClock;
    use crate::connection::Connection;
    use crate::dependency_injection::connection_services::ConnectionObject;
    use crate::mongo_db_adapter::{self, Mongo, MongoDbAdapter, Options};
    use crate::mongo_db_tag_aware_adapter::{self, MongoDbTagAwareAdapter};

    /// `Collection|Database|Client|string $mongo`.
    fn mongo(class: &str, arguments: &PhpArray) -> Result<Mongo> {
        let given = argument(arguments, 0, "mongo").unwrap_or_default();
        let connection = given
            .as_object()
            .and_then(|object| object.downcast_ref::<ConnectionObject>());
        match (connection.map(|c| &c.0), given.as_string()) {
            (Some(Connection::MongoDb(collection)), _) => {
                Ok(Mongo::Collection(Arc::clone(collection)))
            }
            (_, Some(dsn)) => Ok(Mongo::Dsn(dsn.to_string_lossy().into_owned())),
            _ => Err(type_error(
                class,
                "mongo",
                "MongoDB\\Collection|MongoDB\\Database|MongoDB\\Client|string",
                &given,
            )),
        }
    }

    /// `array $options = []`: the names it gives.
    fn options(arguments: &PhpArray) -> Options {
        match argument(arguments, 3, "options") {
            Some(Value::Array(options)) => Options::from_php(&options),
            _ => Options::default(),
        }
    }

    /// `?ClockInterface $clock = null`.
    fn clock(arguments: &PhpArray) -> Option<SharedPsrClock> {
        let clock = argument(arguments, 5, "clock")?;
        symfony_clock::object::clock_of(&clock).map(|clock| clock as SharedPsrClock)
    }

    /// `new MongoDbAdapter($mongo, string $namespace = '', int
    /// $defaultLifetime = 0, array $options = [], ?MarshallerInterface
    /// $marshaller = null, ?ClockInterface $clock = null)`.
    pub(super) fn new_adapter(arguments: &PhpArray) -> Result<Value> {
        let class = mongo_db_adapter::CLASS;
        let adapter = MongoDbAdapter::create(
            mongo(class, arguments)?,
            &string_argument(arguments, 1, "namespace", b""),
            int_argument(arguments, 2, "defaultLifetime"),
            options(arguments),
            marshaller(arguments, 4),
            clock(arguments),
        )
        .map_err(|e| error(&e))?;
        Ok(Value::new_object(PoolObject::pruneable(
            class,
            &Arc::new(adapter),
        )))
    }

    /// `new MongoDbTagAwareAdapter(...)`, with the arguments of
    /// `MongoDbAdapter`.
    pub(super) fn new_tag_aware_adapter(arguments: &PhpArray) -> Result<Value> {
        let class = mongo_db_tag_aware_adapter::CLASS;
        let adapter = MongoDbTagAwareAdapter::create(
            mongo(class, arguments)?,
            &string_argument(arguments, 1, "namespace", b""),
            int_argument(arguments, 2, "defaultLifetime"),
            options(arguments),
            marshaller(arguments, 4),
            clock(arguments),
        )
        .map_err(|e| error(&e))?;
        Ok(Value::new_object(PoolObject::tag_aware(class, adapter)))
    }
}

/// Registers the constructors.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add_constructor(
        registry,
        ProxyAdapter::CLASS,
        None,
        &[PRUNEABLE_INTERFACE],
        new_proxy_adapter,
    );
    let parent = Some(abstract_adapter::CLASS);
    add_constructor(registry, apcu_adapter::CLASS, parent, &[], new_apcu_adapter);
    #[cfg(feature = "memcached")]
    add_constructor(
        registry,
        crate::memcached_adapter::CLASS,
        parent,
        &[],
        memcached::new_adapter,
    );
    #[cfg(feature = "mongodb")]
    add_constructor(
        registry,
        crate::mongo_db_adapter::CLASS,
        parent,
        &[PRUNEABLE_INTERFACE],
        mongodb::new_adapter,
    );
    #[cfg(any(feature = "mongodb", feature = "pdo", feature = "redis"))]
    let tag_aware =
        |registry: &mut ClassRegistry, class: &str, new: fn(&PhpArray) -> Result<Value>| {
            add_constructor(
                registry,
                class,
                Some(ABSTRACT_TAG_AWARE_ADAPTER),
                &[PRUNEABLE_INTERFACE],
                new,
            );
        };
    #[cfg(feature = "mongodb")]
    tag_aware(
        registry,
        crate::mongo_db_tag_aware_adapter::CLASS,
        mongodb::new_tag_aware_adapter,
    );
    #[cfg(feature = "pdo")]
    tag_aware(
        registry,
        crate::pdo_tag_aware_adapter::CLASS,
        pdo::new_tag_aware_adapter,
    );
    #[cfg(feature = "redis")]
    tag_aware(
        registry,
        crate::redis_tag_aware_adapter::CLASS,
        redis::new_tag_aware_adapter,
    );
}
