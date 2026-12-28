//! The class metadata a container creates `EnvVarProcessor` and
//! `StaticEnvVarLoader` from, and the bridges between their Rust traits
//! and the PHP values a container gives: an env var loader is any object
//! with `loadEnvVars()`, the loaders an iterable value.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::reflection::engine::call;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};

use crate::argument::RewindableGenerator;
use crate::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use crate::container::EnvProcessorObject;
use crate::env_var_loader_interface::EnvVarLoaderInterface;
use crate::env_var_processor::{EnvVarLoaders, EnvVarProcessor};
use crate::exception::{Error, ErrorKind, Result};
use crate::static_env_var_loader::StaticEnvVarLoader;

/// `EnvVarProcessor::class`.
pub const ENV_VAR_PROCESSOR: &str = "Symfony\\Component\\DependencyInjection\\EnvVarProcessor";

/// `EnvVarProcessorInterface::class`.
pub const ENV_VAR_PROCESSOR_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\EnvVarProcessorInterface";

/// `StaticEnvVarLoader::class`.
pub const STATIC_ENV_VAR_LOADER: &str =
    "Symfony\\Component\\DependencyInjection\\StaticEnvVarLoader";

/// `EnvVarLoaderInterface::class`.
pub const ENV_VAR_LOADER_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\EnvVarLoaderInterface";

/// `ResetInterface::class`.
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";

fn from_thrown(thrown: &Thrown) -> Error {
    Error::new(
        ErrorKind::Other(thrown.class.clone()),
        thrown.message.to_string_lossy().into_owned(),
    )
}

/// An env var loader object: `$loader->loadEnvVars()`.
struct ObjectLoader(Object);

impl EnvVarLoaderInterface for ObjectLoader {
    fn load_env_vars(&self) -> Result<PhpArray> {
        match call(&self.0, "loadEnvVars", &[]).map_err(|e| from_thrown(&e))? {
            Value::Array(vars) => Ok(vars),
            other => Err(Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{}::loadEnvVars(): Return value must be of type array, {} returned",
                    self.0.class(),
                    other.debug_type()
                ),
            )),
        }
    }
}

/// The loader behind `value`: the Rust one of a [`LoaderObject`], else
/// the object called by method name.
fn loader_of(value: &Value) -> Result<Arc<dyn EnvVarLoaderInterface>> {
    match value {
        Value::Object(object) => Ok(object.downcast_ref::<LoaderObject>().map_or_else(
            || Arc::new(ObjectLoader(object.clone())) as Arc<dyn EnvVarLoaderInterface>,
            |l| l.loader.clone(),
        )),
        other => Err(Error::new(
            ErrorKind::Other("Error".to_owned()),
            format!(
                "Call to a member function loadEnvVars() on {}",
                other.debug_type()
            ),
        )),
    }
}

/// The loaders a container gives (`tagged_iterator`): an array or a
/// `RewindableGenerator`.
struct ValueLoaders(Value);

impl EnvVarLoaders for ValueLoaders {
    fn loaders(&self) -> Box<dyn Iterator<Item = Result<Arc<dyn EnvVarLoaderInterface>>> + '_> {
        match &self.0 {
            Value::Array(array) => Box::new(array.values().map(loader_of)),
            Value::Object(object) => match object.downcast_ref::<RewindableGenerator>() {
                Some(generator) => Box::new(
                    generator
                        .get_iterator()
                        .map(|pair| pair.and_then(|(_, value)| loader_of(&value))),
                ),
                None => Box::new(std::iter::empty()),
            },
            _ => Box::new(std::iter::empty()),
        }
    }

    fn count(&self) -> Option<usize> {
        match &self.0 {
            Value::Array(array) => Some(array.len()),
            Value::Object(object) => object
                .downcast_ref::<RewindableGenerator>()
                .and_then(|g| g.count().ok())
                .and_then(|c| usize::try_from(c).ok()),
            _ => None,
        }
    }
}

/// An [`EnvVarLoaderInterface`] as a service object.
pub struct LoaderObject {
    class: String,
    loader: Arc<dyn EnvVarLoaderInterface>,
}

impl LoaderObject {
    pub fn new(class: impl Into<String>, loader: Arc<dyn EnvVarLoaderInterface>) -> Self {
        Self {
            class: class.into(),
            loader,
        }
    }
}

impl std::fmt::Debug for LoaderObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}#{:p}", self.class, std::ptr::from_ref(self))
    }
}

impl PhpObject for LoaderObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case(ENV_VAR_LOADER_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        vec!["loadEnvVars".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("loadEnvVars") {
            return None;
        }
        Some(
            self.loader
                .load_env_vars()
                .map(Value::Array)
                .map_err(|e| Thrown::new(e.class(), e.message(), e.code())),
        )
    }
}

fn argument(arguments: &PhpArray, i: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(i))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

/// The constructors of `EnvVarProcessor` (`ContainerInterface $container,
/// ?\Traversable $loaders = null`) and `StaticEnvVarLoader`
/// (`EnvVarLoaderInterface $envVarLoader`), by position or by name. The
/// processor's container must be a container of this crate (a
/// `Container` or a kernel's shared builder). The metadata the registry
/// already has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = |registry: &ClassRegistry, name: &str, interfaces: &[&str]| {
        registry.class(name).map_or_else(
            || ClassMetadata::class(name).with_interfaces(interfaces),
            |c| (*c).clone(),
        )
    };
    let processor = class(
        registry,
        ENV_VAR_PROCESSOR,
        &[ENV_VAR_PROCESSOR_INTERFACE, RESET_INTERFACE],
    )
    .with_constructor(|arguments| {
        let container = argument(arguments, 0, "container").unwrap_or_default();
        let Some(container) = crate::container_builder::container_handle_of(&container) else {
            return Err(Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{ENV_VAR_PROCESSOR}::__construct(): Argument #1 ($container) must be of type Symfony\\Component\\DependencyInjection\\ContainerInterface, {} given",
                    container.debug_type()
                ),
            ));
        };
        let loaders = argument(arguments, 1, "loaders")
            .filter(|l| !l.is_null())
            .map(|l| Arc::new(ValueLoaders(l)) as Arc<dyn EnvVarLoaders>);
        let processor = Arc::new(EnvVarProcessor::new(container, loaders));
        let reset = processor.clone();
        Ok(Value::new_object(
            EnvProcessorObject::new(ENV_VAR_PROCESSOR, processor)
                .with_interfaces(&[ENV_VAR_PROCESSOR_INTERFACE, RESET_INTERFACE])
                .with_reset(move || reset.reset()),
        ))
    });
    // `public static function getProvidedTypes(): array`, which
    // `RegisterEnvVarProcessorsPass` calls on a kernel's processor
    let processor = if processor
        .methods
        .iter()
        .any(|m| m.name.eq_ignore_ascii_case("getProvidedTypes"))
    {
        processor
    } else {
        let types = PhpArray::from_iter(
            <EnvVarProcessor as crate::env_var_processor_interface::EnvVarProcessorInterface>::get_provided_types()
                .into_iter()
                .map(|(prefix, types)| (Key::from(prefix.as_str()), Value::from(types))),
        );
        processor.with_method(
            MethodMetadata::public("getProvidedTypes")
                .with_static(true)
                .with_return_type("array")
                .with_returns(Value::Array(types)),
        )
    };
    let loader = class(registry, STATIC_ENV_VAR_LOADER, &[ENV_VAR_LOADER_INTERFACE])
        .with_constructor(|arguments| {
            let inner = loader_of(&argument(arguments, 0, "envVarLoader").unwrap_or_default())?;
            Ok(Value::new_object(LoaderObject::new(
                STATIC_ENV_VAR_LOADER,
                Arc::new(StaticEnvVarLoader::new(inner)),
            )))
        });
    for interface in [
        ENV_VAR_PROCESSOR_INTERFACE,
        ENV_VAR_LOADER_INTERFACE,
        RESET_INTERFACE,
        // the id of a service that ServicesBundle defines without a class
        symfony_config::loader::loader_object::LOADER_INTERFACE,
    ] {
        if registry.class(interface).is_none() {
            registry.add_class(ClassMetadata::interface(interface));
        }
    }
    registry.add_class(processor);
    registry.add_class(loader);
}

/// `registry`, with the constructors [`register_classes`] gives when it
/// has none for `EnvVarProcessor`: a booted kernel's container creates
/// its env var processors (PHP's autoloader always finds this package's
/// classes and symfony/config).
pub fn with_run_time_classes(registry: Arc<ClassRegistry>) -> Arc<ClassRegistry> {
    if registry
        .class(ENV_VAR_PROCESSOR)
        .is_some_and(|c| c.constructor.is_some())
        && registry
            .class(symfony_config::loader::loader_object::LOADER_INTERFACE)
            .is_some()
    {
        return registry;
    }
    let mut registry = (*registry).clone();
    register_classes(&mut registry);
    Arc::new(registry)
}
