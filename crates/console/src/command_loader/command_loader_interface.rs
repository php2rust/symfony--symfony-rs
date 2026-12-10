//! Port of Symfony\Component\Console\CommandLoader\CommandLoaderInterface.php:
//! what loads commands on demand, by name.
//!
//! Each method returns a `Result`, as a PHP implementation can throw
//! from any of them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console CommandLoader/CommandLoaderInterface.php

use crate::application::SharedCommand;
use crate::exception::Result;

/// `CommandLoaderInterface`.
pub trait CommandLoaderInterface: Send + Sync {
    /// `get($name)`: loads a command; `CommandNotFoundException` when it
    /// does not exist.
    fn get(&self, name: &str) -> Result<SharedCommand>;

    /// `has($name)`: checks if a command exists.
    fn has(&self, name: &str) -> Result<bool>;

    /// `getNames()`.
    fn get_names(&self) -> Result<Vec<String>>;
}
