//! The `config_cache_factory` service and its resource checkers as PHP
//! objects, with their constructors for a container's class registry:
//! `ResourceCheckerConfigCacheFactory` over the
//! `config_cache.resource_checker` services, `SelfCheckingResourceChecker`
//! and `ContainerParametersResourceChecker`. Not upstream's: PHP objects
//! are their own handles.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_value::value::PhpObject;
use php_value::{Key, PhpArray, Value};
use symfony_config::config_cache::ResourceCheckerInterface;
use symfony_config::config_cache_factory::ResourceCheckerConfigCacheFactory;
use symfony_config::resource::SelfCheckingResourceChecker;

use super::ContainerParametersResourceChecker;
use crate::argument::rewindable_generator::RewindableGenerator;
use crate::class_metadata::{ClassMetadata, ClassRegistry};
use crate::container_interface::ContainerInterface;
use crate::{Error, ErrorKind};

/// `Symfony\Component\Config\ResourceCheckerConfigCacheFactory`.
pub const RESOURCE_CHECKER_CONFIG_CACHE_FACTORY: &str =
    "Symfony\\Component\\Config\\ResourceCheckerConfigCacheFactory";

/// A resource checker in a PHP value.
pub struct ResourceCheckerObject(Arc<dyn ResourceCheckerInterface>);

impl fmt::Debug for ResourceCheckerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ResourceCheckerObject({})", self.0.class())
    }
}

impl ResourceCheckerObject {
    /// The checker as a PHP value.
    pub fn value(checker: Arc<dyn ResourceCheckerInterface>) -> Value {
        Value::new_object(Self(checker))
    }

    /// `$value instanceof ResourceCheckerInterface`: the checker.
    pub fn of(value: &Value) -> Option<Arc<dyn ResourceCheckerInterface>> {
        let Value::Object(object) = value else {
            return None;
        };
        object
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for ResourceCheckerObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.0.class())
            || class.eq_ignore_ascii_case("Symfony\\Component\\Config\\ResourceCheckerInterface")
    }
}

/// `new ResourceCheckerConfigCacheFactory($resourceCheckers)` in a PHP
/// value.
#[derive(Clone)]
pub struct ConfigCacheFactoryObject(ResourceCheckerConfigCacheFactory);

impl fmt::Debug for ConfigCacheFactoryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConfigCacheFactoryObject")
    }
}

impl ConfigCacheFactoryObject {
    /// `$value instanceof ResourceCheckerConfigCacheFactory`: the factory.
    pub fn of(value: &Value) -> Option<ResourceCheckerConfigCacheFactory> {
        let Value::Object(object) = value else {
            return None;
        };
        object.downcast_ref::<Self>().map(|object| object.0.clone())
    }
}

impl PhpObject for ConfigCacheFactoryObject {
    fn class(&self) -> &str {
        RESOURCE_CHECKER_CONFIG_CACHE_FACTORY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(RESOURCE_CHECKER_CONFIG_CACHE_FACTORY)
            || class.eq_ignore_ascii_case("Symfony\\Component\\Config\\ConfigCacheFactoryInterface")
    }
}

fn first_argument(arguments: &PhpArray, name: &str) -> Value {
    arguments
        .get(&Key::Int(0))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// The checkers of an `iterable $resourceCheckers` argument.
fn checkers(value: &Value) -> crate::Result<Vec<Arc<dyn ResourceCheckerInterface>>> {
    let values: Vec<Value> = match value {
        Value::Array(array) => array.values().cloned().collect(),
        Value::Object(object) => match object.downcast_ref::<RewindableGenerator>() {
            Some(generator) => generator
                .get_iterator()
                .map(|pair| pair.map(|(_, v)| v))
                .collect::<crate::Result<_>>()?,
            None => Vec::new(),
        },
        _ => Vec::new(),
    };
    Ok(values
        .iter()
        .filter_map(ResourceCheckerObject::of)
        .collect())
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> crate::Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Registers the constructors of the config cache factory and its
/// resource checkers.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(
        registry,
        RESOURCE_CHECKER_CONFIG_CACHE_FACTORY,
        |arguments| {
            // read when a cache is made: a container's iterator cannot be
            // read while the container creates this factory
            let resource_checkers = first_argument(arguments, "resourceCheckers");
            Ok(Value::new_object(ConfigCacheFactoryObject(
                ResourceCheckerConfigCacheFactory::lazy(Arc::new(move || {
                    checkers(&resource_checkers).map_err(|e| {
                        symfony_config::Error::new(
                            symfony_config::Class::Other {
                                class: e.class(),
                                exception: true,
                            },
                            e.message().as_bytes(),
                        )
                    })
                })),
            )))
        },
    );
    add(
        registry,
        symfony_config::resource::self_checking_resource_checker::CLASS,
        |_| {
            Ok(ResourceCheckerObject::value(Arc::new(
                SelfCheckingResourceChecker::new(),
            )))
        },
    );
    add(
        registry,
        super::container_parameters_resource_checker::CLASS,
        |arguments| {
            let value = first_argument(arguments, "container");
            let Some(container) = crate::container_builder::container_of(&value) else {
                return Err(Error::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{}::__construct(): Argument #1 ($container) must be of type Symfony\\Component\\DependencyInjection\\ContainerInterface, {} given",
                        super::container_parameters_resource_checker::CLASS,
                        value.debug_type()
                    ),
                ));
            };
            let container: Arc<dyn ContainerInterface> = container;
            Ok(ResourceCheckerObject::value(Arc::new(
                ContainerParametersResourceChecker::new(container),
            )))
        },
    );
}
