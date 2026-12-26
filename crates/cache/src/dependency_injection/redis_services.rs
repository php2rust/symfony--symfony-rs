//! The class metadata a container creates Redis pools from (features
//! `dependency-injection` and `redis`): `RedisAdapter::createConnection()`
//! (the factory of the connection services that `CachePoolPass` defines
//! for a `redis://` provider, through `AbstractAdapter::createConnection()`),
//! giving a [`RedisConnectionObject`], and
//! `new RedisAdapter(...)`, giving a [`RedisAdapterObject`].
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};

use super::system_cache::{
    add_constructor, argument, error, int_argument, string_argument, with_static_method,
};
use crate::marshaller::MarshallerObject;
use crate::redis_adapter::{self, RedisAdapter};
use crate::redis_trait::{self, RedisConnection};

/// What a `RedisAdapter` is an instance of.
const REDIS_ADAPTER_TYPES: &[&str] = &[
    redis_adapter::CLASS,
    crate::abstract_adapter::CLASS,
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Psr\\Log\\LoggerAwareInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// A Redis connection (`\Redis`, `\RedisArray`, `\RedisCluster` or
/// `\Predis\Client`) as a container value.
#[derive(Debug)]
pub struct RedisConnectionObject(pub RedisConnection);

impl php_value::PhpObject for RedisConnectionObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0
            .class()
            .eq_ignore_ascii_case(class.trim_start_matches('\\'))
    }
}

/// A `RedisAdapter` as a container value.
#[derive(Debug)]
pub struct RedisAdapterObject(pub Arc<RedisAdapter>);

impl php_value::PhpObject for RedisAdapterObject {
    fn class(&self) -> &str {
        redis_adapter::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        REDIS_ADAPTER_TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        crate::abstract_adapter::unpruneable_object_methods()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php_value::value::Thrown>> {
        crate::abstract_adapter::call_unpruneable_object_method(&self.0, name, arguments)
    }
}

/// `RedisAdapter::createConnection(string $dsn, array $options = [])`.
fn create_connection(arguments: &PhpArray) -> Result<Value> {
    let dsn = string_argument(arguments, 0, "dsn", b"");
    let options = match argument(arguments, 1, "options") {
        Some(Value::Array(options)) => options,
        _ => PhpArray::new(),
    };
    let connection = redis_trait::create_connection(&String::from_utf8_lossy(&dsn), &options)
        .map_err(|e| error(&e))?;
    Ok(Value::new_object(RedisConnectionObject(connection)))
}

/// `AbstractAdapter::createConnection(string $dsn, array $options = [])`:
/// the Redis DSNs; the memcached, couchbase, MongoDB and PDO connections are not
/// container values here.
fn abstract_create_connection(arguments: &PhpArray) -> Result<Value> {
    let dsn = string_argument(arguments, 0, "dsn", b"");
    if [b"redis:".as_slice(), b"rediss:", b"valkey:", b"valkeys:"]
        .iter()
        .any(|scheme| dsn.starts_with(scheme))
    {
        return create_connection(arguments);
    }
    let pdo = [
        b"mysql:".as_slice(),
        b"oci:",
        b"pgsql:",
        b"sqlsrv:",
        b"sqlite:",
    ]
    .iter()
    .any(|scheme| dsn.starts_with(scheme));
    let other = [
        b"memcached:".as_slice(),
        b"couchbase:",
        b"mongodb:",
        b"mongodb+srv:",
    ]
    .iter()
    .any(|scheme| dsn.starts_with(scheme));
    if other || pdo {
        return Err(Error::logic(
            "AbstractAdapter::createConnection() of a memcached, couchbase, MongoDB or PDO DSN is not ported: only the Redis connections are container values.",
        ));
    }
    Err(Error::new(
        ErrorKind::Other(
            "Symfony\\Component\\Cache\\Exception\\InvalidArgumentException".to_owned(),
        ),
        crate::connection::UNSUPPORTED_DSN,
    ))
}

/// `new RedisAdapter($redis, string $namespace = '', int
/// $defaultLifetime = 0, ?MarshallerInterface $marshaller = null)`: a
/// connection made here.
fn new_redis_adapter(arguments: &PhpArray) -> Result<Value> {
    let redis = argument(arguments, 0, "redis").unwrap_or_default();
    let Some(connection) = redis.as_object().and_then(|o| {
        o.downcast_ref::<RedisConnectionObject>()
            .map(|c| c.0.clone())
    }) else {
        return Err(Error::logic(format!(
            "A Redis connection of type \"{}\" is not ported: RedisAdapter takes a connection from RedisAdapter::createConnection().",
            redis.debug_type()
        )));
    };
    let marshaller = argument(arguments, 3, "marshaller").and_then(|value| {
        value
            .as_object()?
            .downcast_ref::<MarshallerObject>()
            .map(|m| Arc::clone(&m.0))
    });
    let adapter = RedisAdapter::create(
        connection,
        &string_argument(arguments, 1, "namespace", b""),
        int_argument(arguments, 2, "defaultLifetime"),
        marshaller,
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(RedisAdapterObject(Arc::new(adapter))))
}

/// The pool of a [`RedisAdapterObject`].
pub(super) fn redis_pool_of(
    object: &php_value::value::Object,
) -> Option<Arc<dyn crate::adapter::AdapterInterface>> {
    object
        .downcast_ref::<RedisAdapterObject>()
        .map(|pool| pool.0.clone() as Arc<dyn crate::adapter::AdapterInterface>)
}

/// Registers `AbstractAdapter::createConnection()`,
/// `RedisAdapter::createConnection()` and the constructor of
/// `RedisAdapter`; the metadata the registry already has is kept.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add_constructor(
        registry,
        redis_adapter::CLASS,
        Some(crate::abstract_adapter::CLASS),
        &[],
        new_redis_adapter,
    );
    let Some(adapter) = registry.class(redis_adapter::CLASS).map(|c| (*c).clone()) else {
        return;
    };
    registry.add_class(with_static_method(
        adapter,
        "createConnection",
        "Redis|RedisArray|RedisCluster|Predis\\ClientInterface|Relay\\Relay|Relay\\Cluster",
        create_connection,
    ));
    if let Some(abstract_adapter) = registry
        .class(crate::abstract_adapter::CLASS)
        .map(|c| (*c).clone())
    {
        registry.add_class(with_static_method(
            abstract_adapter,
            "createConnection",
            "mixed",
            abstract_create_connection,
        ));
    }
    // `class: Redis` of the connection services
    for class in ["Redis", "RedisArray", "RedisCluster"] {
        if registry.class(class).is_none() {
            registry.add_class(ClassMetadata::class(class));
        }
    }
}
