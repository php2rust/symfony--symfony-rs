//! `Application`'s `$container` (`new Application($name, $version,
//! $container)`): the PSR-11 container the application reads its event
//! dispatcher, argument resolver, command loader and eager commands from
//! when it initializes (`registerContainerServices()`), and, for a
//! Symfony container, the kernel environment of `getLongVersion()`.
//!
//! The container gives PHP values. Which value is an event dispatcher, an
//! argument resolver or a command loader depends on the crate that made
//! it, so the container says (`dispatcher_of()` and the others); a
//! command is a [`SharedCommand`] value. symfony-console cannot depend on
//! symfony-dependency-injection (a cargo cycle), so the Symfony
//! container's adapter is in symfony-console-dependency-injection.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use crate::argument_resolver::argument_resolver::ArgumentResolverInterface;
use crate::command_loader::command_loader_interface::CommandLoaderInterface;
use crate::exception::{ConsoleError, Result};

/// The container of an application.
pub trait ApplicationContainer: Send + Sync {
    /// `$container->has($id)`.
    fn has(&self, id: &str) -> bool;

    /// `$container->get($id)`.
    ///
    /// # Errors
    ///
    /// The container's exception.
    fn get(&self, id: &str) -> Result<Value>;

    /// The container's parameters when it is a
    /// `Symfony\Component\DependencyInjection\ContainerInterface`; `None`
    /// for any other PSR-11 container.
    fn parameters(&self) -> Option<&dyn ContainerParameters> {
        None
    }

    /// The event dispatcher a service value is, if it is one.
    fn dispatcher_of(&self, _service: &Value) -> Option<Arc<dyn EventDispatcherInterface>> {
        None
    }

    /// The argument resolver a service value is, if it is one.
    fn argument_resolver_of(&self, _service: &Value) -> Option<Arc<dyn ArgumentResolverInterface>> {
        None
    }

    /// The command loader a service value is, if it is one.
    fn command_loader_of(&self, _service: &Value) -> Option<Arc<dyn CommandLoaderInterface>> {
        None
    }
}

/// The parameters of a Symfony container.
pub trait ContainerParameters {
    /// `$container->hasParameter($name)`.
    fn has_parameter(&self, name: &str) -> bool;

    /// `$container->getParameter($name)`.
    ///
    /// # Errors
    ///
    /// The container's exception, when there is no such parameter.
    fn get_parameter(&self, name: &str) -> Result<Value>;
}

/// A PSR-11 container as an application's container: commands are its
/// only services the application can use.
pub struct PsrContainer(pub Arc<dyn psr_container::ContainerInterface>);

impl ApplicationContainer for PsrContainer {
    fn has(&self, id: &str) -> bool {
        self.0.has(id.as_bytes())
    }

    fn get(&self, id: &str) -> Result<Value> {
        self.0
            .get(id.as_bytes())
            .map_err(|e| ConsoleError::from_shared_throwable(&e))
    }
}
