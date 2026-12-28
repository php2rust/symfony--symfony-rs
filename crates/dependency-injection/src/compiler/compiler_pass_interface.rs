//! Port of Symfony\Component\DependencyInjection\Compiler\CompilerPassInterface.php.
//!
//! A pass is a [`CompilerPassInterface`] object behind a shared handle,
//! [`Pass`]: the pass list, the compiler and `ContainerBuilder` hold the
//! same object, as PHP holds the same instance (`assertSame()` on passes
//! is [`Pass::ptr_eq`]). The pass's class name is [`CompilerPassInterface::class`]
//! (`$pass::class`, which `Compiler::log()` writes).
//!
//! Upstream: symfony/dependency-injection Compiler/CompilerPassInterface.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::container_builder::ContainerBuilder;
use crate::exception::Result;
use crate::object::{downcast, object_value};

/// `CompilerPassInterface`.
pub trait CompilerPassInterface: Any + Send {
    /// `$pass::class`.
    fn class(&self) -> &str;

    /// `process($container)`.
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()>;
}

/// A shared handle to a compiler pass. Its class name is read once, so
/// a running pass (whose handle is locked) can still be named.
#[derive(Clone)]
pub struct Pass {
    pass: Arc<Mutex<dyn CompilerPassInterface>>,
    class: Arc<str>,
}

impl fmt::Debug for Pass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}#{:p}",
            self.class,
            Arc::as_ptr(&self.pass).cast::<()>()
        )
    }
}

impl Pass {
    pub fn new(pass: impl CompilerPassInterface) -> Self {
        let class = Arc::from(pass.class());
        Self {
            pass: Arc::new(Mutex::new(pass)),
            class,
        }
    }

    fn lock(&self) -> MutexGuard<'_, dyn CompilerPassInterface + 'static> {
        self.pass.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$pass::class`.
    pub fn class(&self) -> String {
        self.class.to_string()
    }

    /// `$pass->process($container)`.
    pub fn process(&self, container: &mut ContainerBuilder) -> Result<()> {
        self.lock().process(container)
    }

    /// `$a === $b`.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.pass), Arc::as_ptr(&other.pass))
    }

    /// Calls `f` with the pass, when it is a `T` (`instanceof`).
    pub fn with<T: CompilerPassInterface, R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        let mut guard = self.lock();
        let any: &mut dyn Any = &mut *guard;
        any.downcast_mut::<T>().map(f)
    }
}

/// A pass is a PHP object of its class: what `new $class()` gives where
/// a class registry's constructor creates a compiler pass
/// (`class_exists(RegisterListenersPass::class)` and `new
/// RegisterListenersPass()` for a pass of another crate).
impl PhpObject for Pass {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl Pass {
    /// The pass as a PHP value.
    pub fn to_value(&self) -> Value {
        object_value(self.clone())
    }

    /// The pass a PHP value holds, if it is one.
    pub fn from_value(value: &Value) -> Option<Self> {
        downcast::<Self>(value).cloned()
    }
}
