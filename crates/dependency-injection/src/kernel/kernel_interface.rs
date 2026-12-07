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

use crate::container_interface::ContainerInterface;
use crate::exception::Result;
use crate::kernel::BundleInterface;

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
}
