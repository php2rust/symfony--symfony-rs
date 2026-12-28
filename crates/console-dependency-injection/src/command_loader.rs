//! `ContainerCommandLoader` and `FactoryCommandLoader` as a container builds them: the classes'
//! constructors for a class registry (`new ContainerCommandLoader($locator,
//! $commandMap)`), the PHP object that holds the loader, and
//! [`command_loader_of`], which gives the loader back from that object
//! (`$container->get('console.command_loader')`).
//!
//! The locator is the PHP value the container gives as the first
//! argument: a `ServiceLocator`, read through PSR-11.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::SharedCommand;
use symfony_console::command_loader::command_loader_interface::CommandLoaderInterface;
use symfony_console::command_loader::container_command_loader::ContainerCommandLoader;
use symfony_console::command_loader::factory_command_loader::{
    CommandFactory, FactoryCommandLoader,
};
use symfony_console::exception::ConsoleError;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::{Error, ErrorKind, Result};

use crate::lazy_command::console_error;

/// `ContainerCommandLoader::class`.
pub const CONTAINER_COMMAND_LOADER: &str =
    "Symfony\\Component\\Console\\CommandLoader\\ContainerCommandLoader";
/// `FactoryCommandLoader::class`.
pub const FACTORY_COMMAND_LOADER: &str =
    "Symfony\\Component\\Console\\CommandLoader\\FactoryCommandLoader";
/// `CommandLoaderInterface::class`.
pub const COMMAND_LOADER_INTERFACE: &str =
    "Symfony\\Component\\Console\\CommandLoader\\CommandLoaderInterface";

/// A PSR-11 container that a PHP value holds: a `ServiceLocator`.
struct LocatorValue(Value);

impl LocatorValue {
    fn locator(&self) -> Option<&ServiceLocator> {
        self.0.as_object()?.downcast_ref::<ServiceLocator>()
    }
}

impl psr_container::ContainerInterface for LocatorValue {
    fn get(&self, id: &[u8]) -> std::result::Result<Value, psr_container::Throwable> {
        match self.locator() {
            Some(locator) => psr_container::ContainerInterface::get(locator, id),
            None => Err(Arc::new(Error::new(
                ErrorKind::Other("Error".to_string()),
                "The command loader's container is not a service locator.".to_string(),
            ))),
        }
    }

    fn has(&self, id: &[u8]) -> bool {
        self.locator()
            .is_some_and(|locator| psr_container::ContainerInterface::has(locator, id))
    }
}

/// The PHP object a container holds for a command loader
/// (`ContainerCommandLoader` or `FactoryCommandLoader`).
#[derive(Clone)]
pub struct CommandLoaderObject {
    class: &'static str,
    loader: Arc<dyn CommandLoaderInterface>,
}

impl std::fmt::Debug for CommandLoaderObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandLoaderObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PhpObject for CommandLoaderObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [self.class, COMMAND_LOADER_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// `new ContainerCommandLoader($container, $commandMap)`, from a
/// container's arguments.
///
/// # Errors
///
/// A `TypeError` when the command map is not an array.
pub fn construct(arguments: &PhpArray) -> Result<Value> {
    let argument = |name: &str, position: i64| {
        arguments
            .get(&Key::from(name))
            .or_else(|| arguments.get(&Key::Int(position)))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let container = argument("container", 0);
    let Value::Array(map) = argument("commandMap", 1) else {
        return Err(Error::new(
            ErrorKind::Other("TypeError".to_string()),
            format!(
                "{CONTAINER_COMMAND_LOADER}::__construct(): Argument #2 ($commandMap) must be of type array, {} given",
                argument("commandMap", 1).value_name()
            ),
        ));
    };
    let command_map = map
        .iter()
        .map(|(name, id)| {
            let name = match name {
                Key::Int(i) => i.to_string(),
                Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            let id = id
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            (name, id)
        })
        .collect();
    let loader = ContainerCommandLoader::new(Arc::new(LocatorValue(container)), command_map);
    Ok(Value::new_object(CommandLoaderObject {
        class: CONTAINER_COMMAND_LOADER,
        loader: Arc::new(loader),
    }))
}

/// `new FactoryCommandLoader($factories)`, from a container's arguments:
/// command names as keys and closures as values.
///
/// # Errors
///
/// A `TypeError` when the factories are not an array. A factory that is
/// not a closure fails when it is called, as an `Error`.
pub fn construct_factory(arguments: &PhpArray) -> Result<Value> {
    let factories = arguments
        .get(&Key::from("factories"))
        .or_else(|| arguments.get(&Key::Int(0)))
        .cloned()
        .unwrap_or(Value::Null);
    let Value::Array(map) = &factories else {
        return Err(Error::new(
            ErrorKind::Other("TypeError".to_string()),
            format!(
                "{FACTORY_COMMAND_LOADER}::__construct(): Argument #1 ($factories) must be of type array, {} given",
                factories.value_name()
            ),
        ));
    };
    let mut entries: Vec<(String, CommandFactory)> = Vec::new();
    for (name, factory) in map.iter() {
        let name = match name {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        };
        let closure = Closure::from_value(factory).cloned();
        let factory: CommandFactory = Arc::new(move || {
            // $factory(): only a closure is callable here.
            let Some(closure) = &closure else {
                return Err(ConsoleError::Thrown(Thrown::new(
                    "Error",
                    "Value not callable",
                    0,
                )));
            };
            let command = closure.invoke(&[]).map_err(|e| console_error(&e))?;
            SharedCommand::from_value(&command).ok_or_else(|| {
                ConsoleError::Thrown(Thrown::new(
                    "TypeError",
                    format!(
                        "{FACTORY_COMMAND_LOADER}::get(): Return value must be of type Symfony\\Component\\Console\\Command\\Command, {} returned",
                        command.value_name()
                    ),
                    0,
                ))
            })
        });
        entries.push((name, factory));
    }
    Ok(Value::new_object(CommandLoaderObject {
        class: FACTORY_COMMAND_LOADER,
        loader: Arc::new(FactoryCommandLoader::new(entries)),
    }))
}

/// The command loader a PHP value holds, if it is one.
pub fn command_loader_of(value: &Value) -> Option<Arc<dyn CommandLoaderInterface>> {
    let object = value.as_object()?.downcast_ref::<CommandLoaderObject>()?;
    Some(Arc::clone(&object.loader))
}

/// Declares the command loader interface and the constructors of
/// `ContainerCommandLoader` and `FactoryCommandLoader` to `registry`.
pub(crate) fn register_classes(registry: &mut ClassRegistry) {
    if registry.class(COMMAND_LOADER_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(COMMAND_LOADER_INTERFACE));
    }
    registry.add_class(
        ClassMetadata::class(CONTAINER_COMMAND_LOADER)
            .with_interfaces(&[COMMAND_LOADER_INTERFACE])
            .with_constructor(construct),
    );
    registry.add_class(
        ClassMetadata::class(FACTORY_COMMAND_LOADER)
            .with_interfaces(&[COMMAND_LOADER_INTERFACE])
            .with_constructor(construct_factory),
    );
}
