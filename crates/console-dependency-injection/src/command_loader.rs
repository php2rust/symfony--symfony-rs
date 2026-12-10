//! `ContainerCommandLoader` as a container builds it: the class's
//! constructor for a class registry (`new ContainerCommandLoader($locator,
//! $commandMap)`), the PHP object that holds the loader, and
//! [`command_loader_of`], which gives the loader back from that object
//! (`$container->get('console.command_loader')`).
//!
//! The locator is the PHP value the container gives as the first
//! argument: a `ServiceLocator`, read through PSR-11.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::array::Key;
use php_value::value::PhpObject;
use php_value::{PhpArray, Value};
use symfony_console::command_loader::command_loader_interface::CommandLoaderInterface;
use symfony_console::command_loader::container_command_loader::ContainerCommandLoader;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::{Error, ErrorKind, Result};

/// `ContainerCommandLoader::class`.
pub const CONTAINER_COMMAND_LOADER: &str =
    "Symfony\\Component\\Console\\CommandLoader\\ContainerCommandLoader";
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

/// The PHP object a container holds for `ContainerCommandLoader`.
#[derive(Clone)]
pub struct CommandLoaderObject(Arc<ContainerCommandLoader>);

impl std::fmt::Debug for CommandLoaderObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl PhpObject for CommandLoaderObject {
    fn class(&self) -> &str {
        CONTAINER_COMMAND_LOADER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [CONTAINER_COMMAND_LOADER, COMMAND_LOADER_INTERFACE]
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
    Ok(Value::new_object(CommandLoaderObject(Arc::new(loader))))
}

/// The command loader a PHP value holds, if it is one.
pub fn command_loader_of(value: &Value) -> Option<Arc<dyn CommandLoaderInterface>> {
    let object = value.as_object()?.downcast_ref::<CommandLoaderObject>()?;
    Some(object.0.clone())
}
