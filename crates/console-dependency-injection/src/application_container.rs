//! A symfony-dependency-injection container as a console application's
//! container (`new Application($name, $version, $container)`): its
//! parameters, and the event dispatcher, argument resolver and command
//! loader values its services are.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::application::{Application, ApplicationContainer, ContainerParameters};
use symfony_console::argument_resolver::argument_resolver::ArgumentResolverInterface;
use symfony_console::command_loader::command_loader_interface::CommandLoaderInterface;
use symfony_console::exception::Result;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_event_dispatcher::dependency_injection::dispatcher_of;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use crate::command_loader::command_loader_of;
use crate::lazy_command::console_error;
use crate::services::ArgumentResolverObject;

/// A Symfony container (`Symfony\Component\DependencyInjection\ContainerInterface`).
pub struct SymfonyContainer(pub Arc<dyn ContainerInterface>);

impl SymfonyContainer {
    /// `new Application($name, $version, $container)`.
    pub fn application(
        name: &str,
        version: &str,
        container: Arc<dyn ContainerInterface>,
    ) -> Application {
        Application::with_container(name, version, Arc::new(Self(container)))
    }
}

impl ApplicationContainer for SymfonyContainer {
    fn has(&self, id: &str) -> bool {
        self.0.has(id)
    }

    fn get(&self, id: &str) -> Result<Value> {
        Ok(self
            .0
            .get(id, InvalidBehavior::Exception)
            .map_err(|e| console_error(&e))?
            .unwrap_or(Value::Null))
    }

    fn parameters(&self) -> Option<&dyn ContainerParameters> {
        Some(self)
    }

    fn dispatcher_of(&self, service: &Value) -> Option<Arc<dyn EventDispatcherInterface>> {
        dispatcher_of(service)
    }

    fn argument_resolver_of(&self, service: &Value) -> Option<Arc<dyn ArgumentResolverInterface>> {
        ArgumentResolverObject::of(service)
    }

    fn command_loader_of(&self, service: &Value) -> Option<Arc<dyn CommandLoaderInterface>> {
        command_loader_of(service)
    }
}

impl ContainerParameters for SymfonyContainer {
    fn has_parameter(&self, name: &str) -> bool {
        self.0.has_parameter(name)
    }

    fn get_parameter(&self, name: &str) -> Result<Value> {
        self.0.get_parameter(name).map_err(|e| console_error(&e))
    }
}
