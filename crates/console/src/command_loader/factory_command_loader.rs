//! Port of Symfony\Component\Console\CommandLoader\FactoryCommandLoader.php:
//! a command loader from factories, by command name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console CommandLoader/FactoryCommandLoader.php

use std::sync::Arc;

use super::command_loader_interface::CommandLoaderInterface;
use crate::application::SharedCommand;
use crate::exception::{ConsoleError, Result};

/// A factory: PHP's callable that returns a new command.
pub type CommandFactory = Arc<dyn Fn() -> Result<SharedCommand> + Send + Sync>;

/// `FactoryCommandLoader`.
pub struct FactoryCommandLoader {
    /// Indexed by command names, in their order.
    factories: Vec<(String, CommandFactory)>,
}

impl FactoryCommandLoader {
    /// `new FactoryCommandLoader($factories)`.
    pub fn new(factories: Vec<(String, CommandFactory)>) -> Self {
        Self { factories }
    }
}

impl CommandLoaderInterface for FactoryCommandLoader {
    fn has(&self, name: &str) -> Result<bool> {
        Ok(self.factories.iter().any(|(n, _)| n == name))
    }

    fn get(&self, name: &str) -> Result<SharedCommand> {
        let Some((_, factory)) = self.factories.iter().find(|(n, _)| n == name) else {
            return Err(ConsoleError::CommandNotFound(
                format!("Command \"{name}\" does not exist."),
                Vec::new(),
            ));
        };
        factory()
    }

    fn get_names(&self) -> Result<Vec<String>> {
        Ok(self.factories.iter().map(|(n, _)| n.clone()).collect())
    }
}
