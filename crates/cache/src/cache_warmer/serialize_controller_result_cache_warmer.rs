//! Port of Symfony\Component\HttpKernel\CacheWarmer\SerializeControllerResultCacheWarmer.php:
//! resolves the return type of the controllers whose result
//! `#[Serialize]` streams without mapping it.
//!
//! It is in this crate because symfony/cache depends on
//! symfony/http-kernel. The controllers' methods and attributes come from
//! a class registry, their return types from the class table.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel CacheWarmer/SerializeControllerResultCacheWarmer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use psr_cache::{CacheItemInterface as _, CacheItemPoolInterface as _};
use symfony_dependency_injection::bundle_support::attribute_argument;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, Visibility, current_class_registry,
};
use symfony_dependency_injection::compiler::class_methods;
use symfony_http_kernel::cache_warmer::CACHE_WARMER_INTERFACE;
use symfony_http_kernel::serialize_attribute;
use symfony_http_kernel::services::argument;
use symfony_type_info::reflection::{Function, Subject};
use symfony_type_info::services::resolver_of;
use symfony_type_info::type_resolver::{TypeResolver, TypeResolverInterface};
use symfony_type_info::{Type, TypeValue, class_table};

use super::{abstract_php_file_cache_warmer as php_file, register_exported_types};
use crate::ArrayAdapter;

/// `SerializeControllerResultCacheWarmer::class`.
pub const SERIALIZE_CONTROLLER_RESULT_CACHE_WARMER: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\SerializeControllerResultCacheWarmer";

/// `final class SerializeControllerResultCacheWarmer extends
/// AbstractPhpFileCacheWarmer` (internal).
pub struct SerializeControllerResultCacheWarmer {
    registry: Arc<ClassRegistry>,
    controllers: Vec<String>,
    php_array_file: String,
    type_resolver: Option<Arc<dyn TypeResolverInterface>>,
}

impl std::fmt::Debug for SerializeControllerResultCacheWarmer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SerializeControllerResultCacheWarmer")
            .field("controllers", &self.controllers)
            .field("php_array_file", &self.php_array_file)
            .finish_non_exhaustive()
    }
}

impl SerializeControllerResultCacheWarmer {
    /// `new SerializeControllerResultCacheWarmer($controllers,
    /// $phpArrayFile, $typeResolver)`, with the classes of `registry`: the
    /// types are cached in the PHP file `$phpArrayFile`.
    pub fn new(
        registry: Arc<ClassRegistry>,
        controllers: Vec<String>,
        php_array_file: impl Into<String>,
        type_resolver: Option<Arc<dyn TypeResolverInterface>>,
    ) -> Self {
        Self {
            registry,
            controllers,
            php_array_file: php_array_file.into(),
            type_resolver,
        }
    }

    /// `warmUp($cacheDir, $buildDir)`: the classes to preload (none).
    ///
    /// # Errors
    ///
    /// The adapter's errors.
    pub fn warm_up(
        &self,
        _cache_dir: &str,
        build_dir: Option<&str>,
    ) -> Result<Vec<String>, Thrown> {
        register_exported_types();
        php_file::warm_up(&self.php_array_file, |array_adapter| {
            self.do_warm_up(array_adapter, build_dir)
        })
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

        let type_resolver = self
            .type_resolver
            .clone()
            .unwrap_or_else(|| Arc::new(TypeResolver::create(None)));

        for controller in &self.controllers {
            let Some(class) = self.registry.class(controller) else {
                return Err(Thrown::new(
                    "ReflectionException",
                    format!("Class \"{controller}\" does not exist"),
                    -1,
                ));
            };

            for (declaring, method) in class_methods(&self.registry, &class) {
                if method.visibility != Visibility::Public {
                    continue;
                }
                // an attribute on the method takes precedence over the one on the class
                let serialize =
                    serialize_of(&method.attributes).or_else(|| serialize_of(&class.attributes));
                let Some(serialize) = serialize else {
                    continue;
                };
                let Some(type_) = streamed_type(&*type_resolver, serialize, &class, &method.name)
                else {
                    continue;
                };

                let key = rawurlencode(format!("{declaring}::{}", method.name).as_bytes());
                let error = |e: psr_cache::Throwable| php_file::cache_thrown(&e);
                let mut item = array_adapter.get_item(&key).map_err(error)?;
                item.set(TypeValue(type_).value());
                array_adapter.save(&item);
            }
        }

        Ok(true)
    }
}

/// The return type of a method whose result is streamed without
/// mapping. The listener reports an error when the controller is
/// called.
fn streamed_type(
    type_resolver: &dyn TypeResolverInterface,
    serialize: &AttributeMetadata,
    class: &ClassMetadata,
    method: &str,
) -> Option<Type> {
    let set = |position, name| {
        attribute_argument(&serialize.arguments, position, name).is_some_and(Value::is_truthy)
    };
    if !set(4, "stream")
        || attribute_argument(&serialize.arguments, 3, "map").is_some_and(|map| !map.is_null())
    {
        return None;
    }
    let method = class_table::method(&class.name, method)?;
    type_resolver
        .resolve(&Subject::Function(Function::Method(&method)), None)
        .ok()
}

/// The first `#[Serialize]` of `attributes`.
fn serialize_of(attributes: &[AttributeMetadata]) -> Option<&AttributeMetadata> {
    attributes.iter().find(|attribute| {
        attribute
            .class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(serialize_attribute::CLASS)
    })
}

impl PhpObject for SerializeControllerResultCacheWarmer {
    fn class(&self) -> &str {
        SERIALIZE_CONTROLLER_RESULT_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            SERIALIZE_CONTROLLER_RESULT_CACHE_WARMER,
            php_file::ABSTRACT_PHP_FILE_CACHE_WARMER,
            CACHE_WARMER_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "isOptional", "warmUp"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "isoptional" => Some(Ok(Value::Bool(true))),
            "warmup" => {
                let string = |index: usize| {
                    arguments
                        .get(index)
                        .filter(|value| !value.is_null())
                        .and_then(Value::to_php_string)
                        .map(|value| value.to_string_lossy().into_owned())
                };
                Some(
                    self.warm_up(&string(0).unwrap_or_default(), string(1).as_deref())
                        .map(|files| {
                            Value::Array(PhpArray::list(files.into_iter().map(Value::from)))
                        }),
                )
            }
            _ => None,
        }
    }
}

/// Declares to `registry` the constructor of
/// [`SerializeControllerResultCacheWarmer`], which reads the classes of
/// the container.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(SERIALIZE_CONTROLLER_RESULT_CACHE_WARMER)
        .map_or_else(
            || {
                ClassMetadata::class(SERIALIZE_CONTROLLER_RESULT_CACHE_WARMER)
                    .with_interfaces(&[CACHE_WARMER_INTERFACE])
            },
            |class| (*class).clone(),
        )
        .with_constructor(|arguments| {
            let string = |value: &Value| {
                value
                    .to_php_string()
                    .map(|value| value.to_string_lossy().into_owned())
            };
            let controllers = argument(arguments, 0, "controllers");
            Ok(Value::new_object(
                SerializeControllerResultCacheWarmer::new(
                    current_class_registry().unwrap_or_default(),
                    controllers
                        .as_array()
                        .map_or_default(|classes| classes.values().filter_map(string).collect()),
                    string(&argument(arguments, 1, "phpArrayFile")).unwrap_or_default(),
                    resolver_of(&argument(arguments, 2, "typeResolver")),
                ),
            ))
        });
    registry.add_class(class);
}
