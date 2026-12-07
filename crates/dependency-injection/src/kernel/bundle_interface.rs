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
use std::sync::Arc;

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

    /// The bundle as `Any`, for a caller that knows its concrete type;
    /// `None` for a bundle that does not offer it.
    fn as_any(&self) -> Option<&dyn Any> {
        None
    }
}
