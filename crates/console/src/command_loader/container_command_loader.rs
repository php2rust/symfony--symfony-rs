//! Port of Symfony\Component\Console\CommandLoader\ContainerCommandLoader.php:
//! a command loader from a PSR-11 container, by command name.
//!
//! The container gives PHP values; a command is one when it holds a
//! [`SharedCommand`] (`SharedCommand::to_value()`), and any other value
//! is refused, as PHP's return type refuses it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console CommandLoader/ContainerCommandLoader.php

use std::sync::Arc;

use psr_container::ContainerInterface;

use super::command_loader_interface::CommandLoaderInterface;
use crate::application::SharedCommand;
use crate::exception::{ConsoleError, Result};

/// `ContainerCommandLoader`.
pub struct ContainerCommandLoader {
    container: Arc<dyn ContainerInterface>,
    /// Command names with their service ids, in their order.
    command_map: Vec<(String, String)>,
}

impl std::fmt::Debug for ContainerCommandLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContainerCommandLoader")
            .field("command_map", &self.command_map)
            .finish_non_exhaustive()
    }
}

impl ContainerCommandLoader {
    /// `new ContainerCommandLoader($container, $commandMap)`: command
    /// names as keys and service ids as values.
    pub fn new(container: Arc<dyn ContainerInterface>, command_map: Vec<(String, String)>) -> Self {
        Self {
            container,
            command_map,
        }
    }

    fn service_id(&self, name: &str) -> Option<&str> {
        self.command_map
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, id)| id.as_str())
    }
}

impl CommandLoaderInterface for ContainerCommandLoader {
    fn get(&self, name: &str) -> Result<SharedCommand> {
        if !self.has(name)? {
            return Err(ConsoleError::CommandNotFound(
                format!("Command \"{name}\" does not exist."),
                Vec::new(),
            ));
        }

        let id = self.service_id(name).unwrap_or_default();
        let service = self
            .container
            .get(id.as_bytes())
            .map_err(|e| ConsoleError::from_shared_throwable(&e))?;
        SharedCommand::from_value(&service).ok_or_else(|| {
            ConsoleError::thrown_at(
                "TypeError",
                &format!(
                    "Symfony\\Component\\Console\\CommandLoader\\ContainerCommandLoader::get(): Return value must be of type Symfony\\Component\\Console\\Command\\Command, {} returned",
                    service.debug_type()
                ),
                0,
                None,
                None,
            )
        })
    }

    fn has(&self, name: &str) -> Result<bool> {
        Ok(self
            .service_id(name)
            .is_some_and(|id| self.container.has(id.as_bytes())))
    }

    fn get_names(&self) -> Result<Vec<String>> {
        Ok(self
            .command_map
            .iter()
            .map(|(name, _)| name.clone())
            .collect())
    }
}
