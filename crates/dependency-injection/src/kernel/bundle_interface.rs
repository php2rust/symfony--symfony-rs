//! Port of Symfony\Component\DependencyInjection\Kernel\BundleInterface.php.
//!
//! A bundle is a shared trait object (`Arc<dyn BundleInterface>`): its
//! methods take `&self`, and a bundle that keeps state keeps it behind
//! interior mutability. `class()` is `$bundle::class`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Kernel/BundleInterface.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::container_builder::ContainerBuilder;
use crate::container_interface::ContainerInterface;
use crate::exception::Result;
use crate::extension::ExtensionInterface;

/// `BundleInterface`.
pub trait BundleInterface: Send + Sync {
    /// `$bundle::class`.
    fn class(&self) -> &str;

    /// `boot()`: boots the bundle.
    fn boot(&self) -> Result<()>;

    /// `shutdown()`: shuts down the bundle.
    fn shutdown(&self) -> Result<()>;

    /// `build($container)`: builds the bundle (registers compiler passes
    /// and the like).
    fn build(&self, container: &mut ContainerBuilder) -> Result<()>;

    /// `getContainerExtension()`: the bundle's container extension, if
    /// any. An error is what it throws (http-kernel's `Bundle` throws a
    /// `LogicException` for an extension of an unexpected alias).
    fn get_container_extension(&self) -> Result<Option<Arc<dyn ExtensionInterface>>>;

    /// `getName()`: the bundle name (the class short name).
    fn get_name(&self) -> String;

    /// `getPath()`: the absolute path of the bundle's directory.
    fn get_path(&self) -> String;

    /// `setContainer($container)`.
    fn set_container(&self, container: Option<Arc<dyn ContainerInterface>>);

    /// `$bundle instanceof $class` for a parent class or an interface
    /// beyond this one (the bundle's own class is [`Self::class`]).
    fn instance_of(&self, _class: &str) -> bool {
        false
    }

    /// The bundle as a compiler pass, for a bundle that implements
    /// `CompilerPassInterface` (`prepareContainer()` adds it before
    /// optimization, priority -10000).
    fn compiler_pass(&self) -> Option<crate::compiler::Pass> {
        None
    }

    /// The bundle as `Any`, for a caller that knows its concrete type;
    /// `None` for a bundle that does not offer it.
    fn as_any(&self) -> Option<&dyn Any> {
        None
    }

    /// `$bundle->registerCommands($application)` when the bundle's class
    /// overrides `Bundle::registerCommands()` (deprecated); `None` when it
    /// does not. The application is the console's `Application`, given as
    /// `Any` because this crate does not depend on the console.
    fn register_commands(
        &self,
        _application: &mut dyn Any,
    ) -> Option<std::result::Result<(), Thrown>> {
        None
    }
}

/// A bundle as a PHP object, for run-time code that calls its methods
/// (`$kernel->getBundles()` hands these out): `getName()` and `getPath()`.
#[derive(Clone)]
pub struct BundleObject(pub Arc<dyn BundleInterface>);

impl fmt::Debug for BundleObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("BundleObject")
            .field(&self.0.class())
            .finish()
    }
}

impl BundleObject {
    /// The bundle as a PHP value.
    pub fn into_value(bundle: Arc<dyn BundleInterface>) -> Value {
        Value::Object(Arc::new(Self(bundle)))
    }

    /// The bundle of a value that [`Self::into_value`] made.
    pub fn of(value: &Value) -> Option<Arc<dyn BundleInterface>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }
}

impl PhpObject for BundleObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.0.class())
            || class.eq_ignore_ascii_case(
                "Symfony\\Component\\DependencyInjection\\Kernel\\BundleInterface",
            )
            || self.0.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        vec!["getName".to_owned(), "getPath".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getname" => Some(Ok(Value::from(self.0.get_name()))),
            "getpath" => Some(Ok(Value::from(self.0.get_path()))),
            _ => None,
        }
    }
}
