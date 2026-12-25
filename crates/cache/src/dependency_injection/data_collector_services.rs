//! The container services of the cache profiling (features
//! `dependency-injection` and `data-collector`): the
//! `TraceableAdapter`/`TraceableTagAwareAdapter` recorders that
//! `CacheCollectorPass` puts in place of each pool, and the
//! `data_collector.cache` service, whose `addInstance()` the pass calls for
//! each recorder.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Thrown, Value};
use symfony_cache_contracts::NamespacedPoolInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_http_kernel::profiler::collector::collector;
use symfony_http_kernel::profiler::services::{
    LATE_COLLECTOR, collector_value_with_methods, register_collector_class,
};

use super::system_cache::pool_of;
use crate::data_collector::{CacheDataCollector, TraceableInstance};
use crate::filesystem_tag_aware_adapter::FilesystemTagAwareAdapterObject;
use crate::traceable_adapter::{Disabled, TraceableAdapter, TraceableTagAwareAdapter};
use crate::{AdapterInterface, TagAwareAdapterInterface};

/// The classes and interfaces of a `TraceableAdapter`.
const TRACEABLE_ADAPTER_TYPES: &[&str] = &[
    TraceableAdapter::CLASS,
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Symfony\\Component\\Cache\\PruneableInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// The classes and interfaces of a `TraceableTagAwareAdapter`.
const TRACEABLE_TAG_AWARE_ADAPTER_TYPES: &[&str] = &[
    TraceableTagAwareAdapter::CLASS,
    "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface",
    "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
];

fn is_type(types: &[&str], class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    types.iter().any(|c| c.eq_ignore_ascii_case(class))
}

/// A `TraceableAdapter` as a PHP object (a container service).
#[derive(Debug)]
pub struct TraceableAdapterObject(pub Arc<TraceableAdapter>);

impl PhpObject for TraceableAdapterObject {
    fn class(&self) -> &str {
        TraceableAdapter::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_type(TRACEABLE_ADAPTER_TYPES, class)
    }

    fn methods(&self) -> Vec<String> {
        pool_methods()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        call_pool_method(&*self.0, name, arguments)
    }
}

/// A `TraceableTagAwareAdapter` as a PHP object (a container service).
#[derive(Debug)]
pub struct TraceableTagAwareAdapterObject(pub Arc<TraceableTagAwareAdapter>);

impl PhpObject for TraceableTagAwareAdapterObject {
    fn class(&self) -> &str {
        TraceableTagAwareAdapter::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_type(TRACEABLE_TAG_AWARE_ADAPTER_TYPES, class) || is_type(TRACEABLE_ADAPTER_TYPES, class)
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = pool_methods();
        methods.push("withSubNamespace".to_owned());
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("withSubNamespace") {
            let namespace = arguments
                .first()
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            return Some(
                self.0
                    .with_sub_namespace(namespace.as_bytes())
                    .map(|pool| Value::new_object(Self(Arc::new(pool))))
                    .map_err(|e| crate::abstract_adapter::to_thrown(&e)),
            );
        }
        call_pool_method(&*self.0, name, arguments)
    }
}

/// The PHP pool methods a recorder service answers.
fn pool_methods() -> Vec<String> {
    [
        "clear",
        "commit",
        "deleteItem",
        "deleteItems",
        "hasItem",
        "prune",
        "reset",
    ]
    .map(str::to_owned)
    .to_vec()
}

/// Calls a PHP pool method on a recorder.
fn call_pool_method(
    pool: &dyn AdapterInterface,
    name: &str,
    arguments: &[Value],
) -> Option<std::result::Result<Value, Thrown>> {
    let thrown = |e| crate::abstract_adapter::to_thrown(&e);
    let string = |i: usize| -> Vec<u8> {
        arguments
            .get(i)
            .and_then(Value::to_php_string)
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
    };
    Some(match name.to_ascii_lowercase().as_str() {
        "clear" => Ok(Value::Bool(pool.clear_prefix(&string(0)))),
        "commit" => Ok(Value::Bool(pool.commit())),
        "prune" => Ok(Value::Bool(pool.prune_pool().unwrap_or(false))),
        "reset" => {
            pool.reset_pool();
            Ok(Value::Null)
        }
        "hasitem" => pool.has_item(&string(0)).map(Value::Bool).map_err(thrown),
        "deleteitem" => pool
            .delete_item(&string(0))
            .map(Value::Bool)
            .map_err(thrown),
        "deleteitems" => {
            let keys: Vec<Vec<u8>> = match arguments.first() {
                Some(Value::Array(keys)) => keys
                    .values()
                    .map(|k| k.to_php_string().unwrap_or_default().as_bytes().to_vec())
                    .collect(),
                _ => Vec::new(),
            };
            let keys: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
            pool.delete_items(&keys).map(Value::Bool).map_err(thrown)
        }
        _ => return None,
    })
}

/// The pool a recorder service is.
pub(super) fn traceable_pool_of(value: &Value) -> Option<Arc<dyn AdapterInterface>> {
    let object = value.as_object()?;
    if let Some(pool) = object.downcast_ref::<TraceableAdapterObject>() {
        return Some(pool.0.clone());
    }
    object
        .downcast_ref::<TraceableTagAwareAdapterObject>()
        .map(|pool| pool.0.clone() as Arc<dyn AdapterInterface>)
}

/// The recorder a value is, as the collector reads it.
fn traceable_instance_of(value: &Value) -> Option<Arc<dyn TraceableInstance>> {
    let object = value.as_object()?;
    if let Some(pool) = object.downcast_ref::<TraceableAdapterObject>() {
        return Some(pool.0.clone());
    }
    object
        .downcast_ref::<TraceableTagAwareAdapterObject>()
        .map(|pool| pool.0.clone() as Arc<dyn TraceableInstance>)
}

/// `$arguments[$i]` or `$arguments[$name]`.
fn argument(arguments: &PhpArray, i: i64, name: &str) -> Value {
    arguments
        .get(&php_value::Key::Int(i))
        .or_else(|| arguments.get(&php_value::Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

fn type_error(class: &str, position: i64, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{position} (${name}) must be of type {type_name}, {} given",
            given.debug_type()
        ),
    )
}

/// `$disabled`, a `?\Closure` (`profiler.is_disabled_state_checker`).
fn disabled(class: &str, value: Value) -> Result<Option<Disabled>> {
    if value.is_null() {
        return Ok(None);
    }
    if Closure::from_value(&value).is_none() {
        return Err(type_error(class, 2, "disabled", "?Closure", &value));
    }
    Ok(Some(Arc::new(move || {
        Closure::from_value(&value)
            .and_then(|c| c.invoke(&[]).ok())
            .is_some_and(|v| v.is_truthy())
    })))
}

/// `new TraceableAdapter($pool, $disabled)`.
fn new_traceable_adapter(arguments: &PhpArray) -> Result<Value> {
    let class = TraceableAdapter::CLASS;
    let pool_value = argument(arguments, 0, "pool");
    let pool = pool_of(&pool_value).ok_or_else(|| {
        type_error(
            class,
            1,
            "pool",
            "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
            &pool_value,
        )
    })?;
    let disabled = disabled(class, argument(arguments, 1, "disabled"))?;
    Ok(Value::new_object(TraceableAdapterObject(Arc::new(
        TraceableAdapter::new(pool, disabled),
    ))))
}

/// `new TraceableTagAwareAdapter($pool, $disabled)`: the pool a
/// `FilesystemTagAwareAdapter` made here (another tag-aware pool is not
/// ported).
fn new_traceable_tag_aware_adapter(arguments: &PhpArray) -> Result<Value> {
    let class = TraceableTagAwareAdapter::CLASS;
    let pool_value = argument(arguments, 0, "pool");
    let pool: Arc<dyn TagAwareAdapterInterface> = match pool_value
        .as_object()
        .and_then(|object| object.downcast_ref::<FilesystemTagAwareAdapterObject>())
    {
        Some(pool) => pool.0.clone(),
        None => {
            return Err(type_error(
                class,
                1,
                "pool",
                "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface",
                &pool_value,
            ));
        }
    };
    let disabled = disabled(class, argument(arguments, 1, "disabled"))?;
    Ok(Value::new_object(TraceableTagAwareAdapterObject(Arc::new(
        TraceableTagAwareAdapter::new(pool, disabled),
    ))))
}

/// `new CacheDataCollector()`: the service, with `addInstance()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a constructor implementation returns a Result"
)]
fn new_cache_data_collector(_arguments: &PhpArray) -> Result<Value> {
    Ok(collector_value_with_methods(
        CacheDataCollector::CLASS,
        collector(Box::new(CacheDataCollector::new())),
        LATE_COLLECTOR,
        &["addInstance"],
        Arc::new(|name, arguments, collector| {
            if !name.eq_ignore_ascii_case("addInstance") {
                return None;
            }
            let instance_name = arguments
                .first()
                .and_then(Value::to_php_string)
                .map_or_default(|s| s.to_string_lossy().into_owned());
            let given = arguments.get(1).cloned().unwrap_or_default();
            let Some(instance) = traceable_instance_of(&given) else {
                return Some(Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::addInstance(): Argument #2 ($instance) must be of type {}, {} given",
                        CacheDataCollector::CLASS,
                        TraceableAdapter::CLASS,
                        given.debug_type()
                    ),
                    0,
                )));
            };
            if let Some(cache) = collector.as_any_mut().downcast_mut::<CacheDataCollector>() {
                cache.add_instance(&instance_name, instance);
            }
            Some(Ok(Value::Null))
        }),
    ))
}

fn add(registry: &mut ClassRegistry, class: &str, constructor: fn(&PhpArray) -> Result<Value>) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of the recorders and of the
/// collector, and the collector class to the profiler storages.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_collector_class(
        CacheDataCollector::CLASS,
        Arc::new(|data| Box::new(CacheDataCollector::from_serialized(data))),
    );
    add(registry, TraceableAdapter::CLASS, new_traceable_adapter);
    add(
        registry,
        TraceableTagAwareAdapter::CLASS,
        new_traceable_tag_aware_adapter,
    );
    add(
        registry,
        CacheDataCollector::CLASS,
        new_cache_data_collector,
    );
}
