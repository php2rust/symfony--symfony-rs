//! Port of Symfony\Component\DependencyInjection\Kernel\KernelInterface.php:
//! the kernel that boots the bundles and holds the container.
//!
//! A kernel is a shared trait object (`Arc<dyn KernelInterface>`); its
//! methods take `&self`. `getBundles()` keeps PHP's array order (bundle
//! names as keys).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Kernel/KernelInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::container_interface::ContainerInterface;
use crate::exception::Result;
use crate::extension::ExtensionInterface;
use crate::kernel::BundleInterface;
use crate::loader::SharedContainer;

/// `KernelInterface`.
pub trait KernelInterface: Send + Sync {
    /// `boot()`: boots the current kernel.
    fn boot(&self) -> Result<()>;

    /// `shutdown()`: shuts down the kernel.
    fn shutdown(&self) -> Result<()>;

    /// `getBundles()`: the registered bundles, by name.
    fn get_bundles(&self) -> Vec<(String, Arc<dyn BundleInterface>)>;

    /// `getBundle($name)`: a registered bundle, or an
    /// `\InvalidArgumentException` when it is not registered.
    fn get_bundle(&self, name: &str) -> Result<Arc<dyn BundleInterface>>;

    /// `locateResource($name)`: the file path of a bundle resource
    /// (`@BundleName/path/to/a/file.something`).
    fn locate_resource(&self, name: &str) -> Result<String>;

    /// `getEnvironment()`.
    fn get_environment(&self) -> String;

    /// `isDebug()`.
    fn is_debug(&self) -> bool;

    /// `getContainer()`: the current container.
    fn get_container(&self) -> Result<Arc<dyn ContainerInterface>>;

    /// `getStartTime()`: the request start timestamp (`-INF` when debug is
    /// off).
    fn get_start_time(&self) -> f64;

    /// `getProjectDir()`.
    fn get_project_dir(&self) -> String;

    /// `getCacheDir()`.
    fn get_cache_dir(&self) -> String;

    /// `getBuildDir()`.
    fn get_build_dir(&self) -> String;

    /// `getShareDir()`.
    fn get_share_dir(&self) -> Option<String>;

    /// `getLogDir()`.
    fn get_log_dir(&self) -> Option<String>;

    /// `$kernel instanceof ExtensionInterface ? $kernel : null`: the
    /// kernel as the container's extension.
    fn as_extension(&self) -> Option<Arc<dyn ExtensionInterface>> {
        None
    }

    /// The protected `initializeBundles()`, which `FrameworkBundle`'s
    /// debug commands call through a closure bound to the kernel: `None`
    /// for a kernel without `KernelTrait`.
    fn initialize_bundles(&self) -> Option<Result<()>> {
        None
    }

    /// The protected `buildContainer()`, which `FrameworkBundle`'s debug
    /// commands call through a closure bound to the kernel or by
    /// reflection: `None` for a kernel without `KernelTrait`.
    fn build_container(&self) -> Option<Result<SharedContainer>> {
        None
    }

    /// The kernel as the PHP object its container holds (`$kernel`): `None`
    /// for a kernel that is none.
    fn object(&self) -> Option<Value> {
        None
    }

    /// `$_SERVER[$name] ?? null` of the globals the kernel reads and
    /// writes (PHP's superglobals): `None` for a kernel without them.
    fn server_value(&self, _name: &str) -> Option<Value> {
        None
    }
}
