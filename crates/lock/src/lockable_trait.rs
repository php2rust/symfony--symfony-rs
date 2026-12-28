//! Port of Symfony\Component\Console\Command\LockableTrait.php: a command
//! that runs once at a time.
//!
//! A command keeps a [`LockableTrait`] (the trait's two properties) and
//! calls [`LockableTrait::lock`] with its own name: the command's
//! `getName()`. An invokable object that is no command calls
//! [`LockableTrait::lock_invokable`] with itself and the name of its
//! `#[AsCommand]` attribute. The lock
//! factory is a [`LockFactoryInterface`] (upstream's `LockFactory`, which
//! a test may replace); by default it is a `FlockStore`'s, since
//! `SemaphoreStore::isSupported()` (the sysvsem extension) is false here.
//!
//! symfony/console uses symfony/lock, so the trait lives here, behind the
//! `console` feature, as symfony-uid's `UidValueResolver` does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Command/LockableTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_console::command::invokable_command::InvokableCommand;
use symfony_console::exception::{ConsoleError, Result};

use crate::exception::Exception as LockException;
use crate::lock_factory::LockFactory;
use crate::lock_interface::LockInterface;
use crate::store::flock_store::FlockStore;

/// `$ttl` of `lock()`: the seconds after which the lock expires, by
/// default. A store that does not expire its locks ignores it.
pub const COMMAND_TTL: Option<f64> = Some(300.0);

/// What `LockableTrait` asks of its `LockFactory`: `createLock($name, $ttl)`.
pub trait LockFactoryInterface: Send + Sync {
    /// `createLock($resource, $ttl)`, with auto-release.
    ///
    /// # Errors
    ///
    /// What the lock factory throws.
    fn create_lock(&self, resource: &str, ttl: Option<f64>) -> Result<Box<dyn LockInterface>>;
}

impl LockFactoryInterface for LockFactory {
    fn create_lock(&self, resource: &str, ttl: Option<f64>) -> Result<Box<dyn LockInterface>> {
        Ok(Box::new(Self::create_lock(self, resource, ttl, true)))
    }
}

/// `LockableTrait`'s state: `$lock` and `$lockFactory`.
#[derive(Default)]
pub struct LockableTrait {
    lock: Option<Box<dyn LockInterface>>,
    lock_factory: Option<Arc<dyn LockFactoryInterface>>,
}

impl std::fmt::Debug for LockableTrait {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LockableTrait")
            .field("locked", &self.lock.is_some())
            .finish_non_exhaustive()
    }
}

/// The class `__METHOD__` names in `lock()`'s error.
const METHOD: &str = "Symfony\\Component\\Console\\Command\\LockableTrait::lock";

impl LockableTrait {
    /// No lock and no lock factory yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// With `$this->lockFactory` set (as a command's constructor may).
    pub fn with_lock_factory(lock_factory: Arc<dyn LockFactoryInterface>) -> Self {
        Self {
            lock: None,
            lock_factory: Some(lock_factory),
        }
    }

    /// `setLockFactory($lockFactory)`: sets the lock factory, unless the
    /// command set one for itself already. In PHP a container with the
    /// lock resource `console` calls it by autowiring; `None` does nothing.
    pub fn set_lock_factory(&mut self, lock_factory: Option<Arc<dyn LockFactoryInterface>>) {
        if self.lock_factory.is_none() {
            self.lock_factory = lock_factory;
        }
    }

    /// The lock factory in use.
    pub fn get_lock_factory(&self) -> Option<&Arc<dyn LockFactoryInterface>> {
        self.lock_factory.as_ref()
    }

    /// `lock($name, $blocking)`: [`Self::lock_for`] with the default TTL
    /// of a command, [`COMMAND_TTL`].
    ///
    /// # Errors
    ///
    /// As [`Self::lock_for`].
    pub fn lock(
        &mut self,
        name: Option<&str>,
        blocking: bool,
        command_name: Option<&str>,
    ) -> Result<bool> {
        self.lock_for(name, blocking, COMMAND_TTL, command_name)
    }

    /// `lock($name, $blocking, $ttl)`: locks the command. The lock expires
    /// after `ttl` seconds in the stores that expire locks; `None` is the
    /// default of the store. Without a name, the
    /// lock takes `command_name` (the command's name or its `#[AsCommand]`
    /// name).
    ///
    /// # Errors
    ///
    /// A `LogicException` when a lock is already in place, or when no name
    /// is known; what the lock store throws.
    pub fn lock_for(
        &mut self,
        name: Option<&str>,
        blocking: bool,
        ttl: Option<f64>,
        command_name: Option<&str>,
    ) -> Result<bool> {
        if self.lock.is_some() {
            return Err(ConsoleError::Logic(
                "A lock is already in place.".to_owned(),
            ));
        }

        let lock_factory = if let Some(lock_factory) = &self.lock_factory {
            Arc::clone(lock_factory)
        } else {
            // SemaphoreStore::isSupported() is false here (no sysvsem):
            // new FlockStore()
            let lock_factory: Arc<dyn LockFactoryInterface> = Arc::new(LockFactory::new(Arc::new(
                FlockStore::new(None).map_err(|e| thrown(&e))?,
            )));
            self.lock_factory = Some(Arc::clone(&lock_factory));
            lock_factory
        };

        // !$name: "" and "0" are false
        let truthy = |name: &&str| !name.is_empty() && *name != "0";
        let name = match name.filter(truthy) {
            Some(name) => name,
            None => command_name.ok_or_else(|| {
                ConsoleError::Logic(format!(
                    "Lock name missing: provide it via \"{METHOD}()\", #[AsCommand] attribute, or by extending Command class."
                ))
            })?,
        };

        let lock = lock_factory.create_lock(name, ttl)?;
        if !lock.acquire(blocking).map_err(|e| thrown(&e))? {
            return Ok(false);
        }
        self.lock = Some(lock);

        Ok(true)
    }

    /// `lock($name, $blocking, $ttl)` of an invokable object that is no
    /// `Command`: `this` is the object. Without a name, the lock takes the
    /// name of the command that runs the object, or else that of its class's
    /// `#[AsCommand]`, `attribute_name`, without the aliases.
    ///
    /// # Errors
    ///
    /// As [`Self::lock`].
    pub fn lock_invokable(
        &mut self,
        name: Option<&str>,
        blocking: bool,
        ttl: Option<f64>,
        this: &Value,
        attribute_name: Option<&str>,
    ) -> Result<bool> {
        let running = InvokableCommand::get_running_command_name(this);
        let command_name = match &running {
            Some(name) => Some(name.as_str()),
            None => attribute_name.map(|name| {
                let name = name.trim_start_matches('|');
                name.split_once('|').map_or(name, |(first, _)| first)
            }),
        };

        self.lock_for(name, blocking, ttl, command_name)
    }

    /// `release()`: releases the command lock if there is one.
    ///
    /// # Errors
    ///
    /// What the lock store throws.
    pub fn release(&mut self) -> Result<()> {
        if let Some(lock) = self.lock.take() {
            lock.release().map_err(|e| thrown(&e))?;
        }
        Ok(())
    }
}

/// A lock exception as PHP's object.
fn thrown(error: &LockException) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        format!(
            "Symfony\\Component\\Lock\\Exception\\{}",
            error.class_name()
        ),
        error.message(),
        error.code(),
    ))
}
