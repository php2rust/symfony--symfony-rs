//! Port of Symfony\Bundle\FrameworkBundle\Kernel\MicroKernelTrait.php: a
//! kernel that provides configuration hooks.
//!
//! PHP's `class Kernel extends BaseKernel { use MicroKernelTrait; }` is a
//! [`MicroKernelSubclass`] under [`MicroKernel`], which is the
//! [`KernelSubclass`] http-kernel's `Kernel` puts under `AbstractKernel`:
//! `Kernel::create($env, $debug, MicroKernel::new($kernel))`. The hooks
//! default to what the trait gives a kernel, `KernelTrait`'s methods
//! included (its `getCacheDir()`, `getBuildDir()` and `getShareDir()`
//! read `APP_CACHE_DIR`, `APP_BUILD_DIR` and `APP_SHARE_DIR`, where
//! `Kernel`'s do not), and an override can still call them
//! ([`micro`]'s functions, and `AbstractKernel`'s `do_*()`).
//!
//! `registerContainerConfiguration()`'s closure is called directly on the
//! container. `loadRoutes()` and `configureRoutes()` are not ported: they
//! need symfony/routing's loaders and `RoutingConfigurator`, which are
//! not ported; the `framework.router` configuration still names
//! `kernel::loadRoutes`, as upstream's does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Kernel/MicroKernelTrait.php

use std::sync::{Arc, PoisonError};

use php_value::array::Key;
use php_value::{PhpArray, Value, php_array};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    BundleClasses, BundleInterface, SERVICES_BUNDLE, ServicesBundle,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFileLoader, SharedContainer};
use symfony_http_kernel::kernel::{
    AppKernel, HttpKernelObject, KernelMethods, KernelSubclass, bundle_namespace,
};

use crate::FrameworkBundle;
use crate::dependency_injection::Platform;

/// The application kernel under a [`MicroKernel`].
pub type MicroAppKernel<K> = AppKernel<MicroKernel<K>>;

/// The methods a kernel that uses `MicroKernelTrait` may override; each
/// defaults to the trait's (or `KernelTrait`'s, or `Kernel`'s).
pub trait MicroKernelSubclass: Send + Sync + Sized + 'static {
    /// `static::class`.
    fn class(&self) -> &str;

    /// `(new \ReflectionObject($this))->getFileName()`.
    fn file_name(&self) -> Option<String> {
        None
    }

    /// `$this instanceof $class` beyond `Kernel`'s parents.
    fn instance_of(&self, _class: &str) -> bool {
        false
    }

    /// What the PHP runtime reports to `FrameworkBundle`'s extension
    /// (`new FrameworkBundle()` in `registerBundles()`).
    fn platform(&self) -> Platform {
        Platform::default()
    }

    /// `boot()`.
    fn boot(&self, kernel: &MicroAppKernel<Self>) -> Result<()> {
        kernel.parent_kernel_boot()
    }

    /// `shutdown()`.
    fn shutdown(&self, kernel: &MicroAppKernel<Self>) -> Result<()> {
        kernel.parent_kernel_shutdown()
    }

    /// `getProjectDir()`.
    fn get_project_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        kernel.parent_get_project_dir()
    }

    /// `getCacheDir()`: `KernelTrait`'s.
    fn get_cache_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        kernel.do_get_cache_dir()
    }

    /// `getBuildDir()`: `KernelTrait`'s.
    fn get_build_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        kernel.do_get_build_dir()
    }

    /// `getConfigDir()`.
    fn get_config_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        kernel.do_get_config_dir()
    }

    /// `getShareDir()`: `KernelTrait`'s.
    fn get_share_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        kernel.do_get_share_dir()
    }

    /// `getLogDir()`.
    fn get_log_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        micro::get_log_dir(kernel)
    }

    /// `getCharset()`.
    fn get_charset(&self, _kernel: &MicroAppKernel<Self>) -> String {
        "UTF-8".to_owned()
    }

    /// `build($container)`.
    fn build(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _container: &mut ContainerBuilder,
    ) -> Result<()> {
        Ok(())
    }

    /// The class `configureContainer()`'s first parameter is typed with,
    /// `None` when it has none or a builtin type. Anything but a
    /// `ContainerConfigurator` (or a parent of it) makes
    /// `registerContainerConfiguration()` call it with `($container,
    /// $loader)` and stop there.
    fn configure_container_type(&self) -> Option<&'static str> {
        Some("Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ContainerConfigurator")
    }

    /// `configureContainer(...)`.
    fn configure_container(
        &self,
        kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        kernel.do_configure_container(container)
    }

    /// `getBundlesDefinition()`.
    fn get_bundles_definition(
        &self,
        kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<(String, PhpArray)>> {
        micro::get_bundles_definition(kernel)
    }

    /// `registerBundles()`.
    fn register_bundles(
        &self,
        kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        micro::register_bundles(kernel)
    }

    /// `registerContainerConfiguration($loader)`.
    fn register_container_configuration(
        &self,
        kernel: &MicroAppKernel<Self>,
        container: &SharedContainer,
        loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        micro::register_container_configuration(kernel, container, loader)
    }

    /// `getAllowedEnvs()`.
    fn get_allowed_envs(&self) -> Vec<String> {
        Vec::new()
    }

    /// `getKernelParameters()`.
    fn get_kernel_parameters(&self, kernel: &MicroAppKernel<Self>) -> Result<PhpArray> {
        micro::get_kernel_parameters(kernel)
    }

    /// `getHttpKernel()`.
    fn get_http_kernel(&self, kernel: &MicroAppKernel<Self>) -> Result<HttpKernelObject> {
        kernel.parent_get_http_kernel()
    }

    /// The bundle classes `config/bundles.php` and `#[RequiredBundle]`
    /// name; [`MicroKernel`] adds `FrameworkBundle`.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new()
    }

    /// The Rust port of `config/bundles.php`, if any.
    fn bundles_file(&self, _path: &str) -> Option<PhpArray> {
        None
    }

    /// Registers the Rust ports of the PHP configuration files.
    fn register_php_files(&self, _loader: &PhpFileLoader) {}

    /// The classes the container reflects and creates services from.
    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        None
    }
}

/// `use MicroKernelTrait;`: the [`KernelSubclass`] of a
/// [`MicroKernelSubclass`].
pub struct MicroKernel<K> {
    inner: K,
    bundle_classes: BundleClasses,
}

impl<K: MicroKernelSubclass> MicroKernel<K> {
    /// The kernel `inner`, with `FrameworkBundle` and the
    /// `ServicesBundle` it requires among its bundle classes (PHP's
    /// autoloader finds both) unless it names them itself.
    pub fn new(inner: K) -> Self {
        let mut bundle_classes = inner.bundle_classes();
        if !bundle_classes.exists(SERVICES_BUNDLE) {
            bundle_classes = bundle_classes.with(SERVICES_BUNDLE, Vec::new(), || {
                Arc::new(ServicesBundle::bundle())
            });
        }
        if !bundle_classes.exists(FrameworkBundle::CLASS) {
            let platform = inner.platform();
            bundle_classes = bundle_classes.with(
                FrameworkBundle::CLASS,
                FrameworkBundle::required_bundles(),
                move || Arc::new(FrameworkBundle::new(platform.clone())),
            );
        }
        Self {
            inner,
            bundle_classes,
        }
    }

    /// The application kernel's own methods.
    pub fn inner(&self) -> &K {
        &self.inner
    }
}

/// What `MicroKernelTrait` gives a kernel, for an override to call.
pub mod micro {
    use super::{
        Arc, BundleInterface, FrameworkBundle, KernelMethods, Key, LoaderInterface, MicroAppKernel,
        MicroKernelSubclass, PhpArray, PoisonError, Result, SharedContainer, Value,
        bundle_namespace, php_array,
    };

    /// `getLogDir()`: `$_SERVER['APP_LOG_DIR'] ?? parent::getLogDir()`.
    pub fn get_log_dir<K: MicroKernelSubclass>(
        kernel: &MicroAppKernel<K>,
    ) -> Result<Option<String>> {
        let dir = kernel
            .globals()
            .server
            .get(&Key::from("APP_LOG_DIR"))
            .filter(|v| !matches!(v, Value::Null))
            .cloned();
        match dir {
            Some(dir) => Ok(Some(
                dir.to_php_string()
                    .map_or_default(|s| s.to_string_lossy().into_owned()),
            )),
            None => Ok(Some(format!("{}/var/log", kernel.project_dir()?))),
        }
    }

    /// `registerBundles()`: `FrameworkBundle` without a bundles file, or
    /// the bundles enabled in this environment.
    pub fn register_bundles<K: MicroKernelSubclass>(
        kernel: &MicroAppKernel<K>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let bundles_path = kernel.get_bundles_path()?;
        if !symfony_finder::fs::is_file(bundles_path.as_bytes()) {
            let platform = kernel.subclass().subclass().inner.platform();
            return Ok(vec![Arc::new(FrameworkBundle::new(platform))]);
        }
        kernel.do_register_bundles()
    }

    /// `getBundlesDefinition()`: `KernelTrait`'s, or `FrameworkBundle`
    /// in all environments.
    pub fn get_bundles_definition<K: MicroKernelSubclass>(
        kernel: &MicroAppKernel<K>,
    ) -> Result<Vec<(String, PhpArray)>> {
        let definition = kernel.do_get_bundles_definition()?;
        if definition.is_empty() {
            return Ok(vec![(
                FrameworkBundle::CLASS.to_owned(),
                php_array!["all" => true],
            )]);
        }
        Ok(definition)
    }

    /// `registerContainerConfiguration($loader)`: `KernelTrait`'s, then
    /// the router's resource and the `kernel` service's tags.
    pub fn register_container_configuration<K: MicroKernelSubclass>(
        kernel: &MicroAppKernel<K>,
        container: &SharedContainer,
        loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        kernel.do_register_container_configuration(container, loader)?;

        let mut container = container.lock().unwrap_or_else(PoisonError::into_inner);
        container.load_from_extension(
            "framework",
            Some(php_array![
                "router" => php_array![
                    "resource" => "kernel::loadRoutes",
                    "type" => "service",
                ],
            ]),
        )?;

        let kernel_definition = container.get_definition("kernel")?;
        kernel_definition.add_tag("controller.service_arguments", PhpArray::new());
        kernel_definition.add_tag("routing.route_loader", PhpArray::new());
        kernel_definition.set_autoconfigured(true);
        Ok(())
    }

    /// `getKernelParameters()`: `KernelTrait`'s, the charset and each
    /// bundle's namespace.
    pub fn get_kernel_parameters<K: MicroKernelSubclass>(
        kernel: &MicroAppKernel<K>,
    ) -> Result<PhpArray> {
        let mut parameters = kernel.do_get_kernel_parameters()?;
        parameters.insert(
            Key::from("kernel.charset"),
            Value::from(kernel.get_charset()),
        );

        let key = Key::from("kernel.bundles_metadata");
        let mut metadata = match parameters.get(&key) {
            Some(Value::Array(metadata)) => metadata.clone(),
            _ => PhpArray::new(),
        };
        for (name, bundle) in kernel.bundles() {
            let name = Key::from(name.as_str());
            let mut bundle_metadata = match metadata.get(&name) {
                Some(Value::Array(m)) => m.clone(),
                _ => PhpArray::new(),
            };
            bundle_metadata.insert(
                Key::from("namespace"),
                Value::from(bundle_namespace(&bundle)),
            );
            metadata.insert(name, Value::Array(bundle_metadata));
        }
        parameters.insert(key, Value::Array(metadata));

        Ok(parameters)
    }
}

impl<K: MicroKernelSubclass> KernelSubclass for MicroKernel<K> {
    fn class(&self) -> &str {
        self.inner.class()
    }

    fn file_name(&self) -> Option<String> {
        self.inner.file_name()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.inner.instance_of(class)
    }

    fn boot(&self, kernel: &AppKernel<Self>) -> Result<()> {
        self.inner.boot(kernel)
    }

    fn shutdown(&self, kernel: &AppKernel<Self>) -> Result<()> {
        self.inner.shutdown(kernel)
    }

    fn get_project_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        self.inner.get_project_dir(kernel)
    }

    fn get_cache_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        self.inner.get_cache_dir(kernel)
    }

    fn get_build_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        self.inner.get_build_dir(kernel)
    }

    fn get_share_dir(&self, kernel: &AppKernel<Self>) -> Result<Option<String>> {
        self.inner.get_share_dir(kernel)
    }

    fn get_config_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        self.inner.get_config_dir(kernel)
    }

    fn get_log_dir(&self, kernel: &AppKernel<Self>) -> Result<Option<String>> {
        self.inner.get_log_dir(kernel)
    }

    fn get_charset(&self, kernel: &AppKernel<Self>) -> String {
        self.inner.get_charset(kernel)
    }

    fn build(&self, kernel: &AppKernel<Self>, container: &mut ContainerBuilder) -> Result<()> {
        self.inner.build(kernel, container)
    }

    fn configure_container_type(&self) -> Option<&'static str> {
        self.inner.configure_container_type()
    }

    fn configure_container(
        &self,
        kernel: &AppKernel<Self>,
        container: &ContainerConfigurator,
        loader: &Arc<dyn LoaderInterface>,
        builder: &SharedContainer,
    ) -> Result<()> {
        self.inner
            .configure_container(kernel, container, loader, builder)
    }

    fn get_bundles_definition(&self, kernel: &AppKernel<Self>) -> Result<Vec<(String, PhpArray)>> {
        self.inner.get_bundles_definition(kernel)
    }

    fn register_bundles(&self, kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        self.inner.register_bundles(kernel)
    }

    fn register_container_configuration(
        &self,
        kernel: &AppKernel<Self>,
        container: &SharedContainer,
        loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        self.inner
            .register_container_configuration(kernel, container, loader)
    }

    fn get_allowed_envs(&self) -> Vec<String> {
        self.inner.get_allowed_envs()
    }

    fn get_kernel_parameters(&self, kernel: &AppKernel<Self>) -> Result<PhpArray> {
        self.inner.get_kernel_parameters(kernel)
    }

    fn get_http_kernel(&self, kernel: &AppKernel<Self>) -> Result<HttpKernelObject> {
        self.inner.get_http_kernel(kernel)
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn bundles_file(&self, path: &str) -> Option<PhpArray> {
        self.inner.bundles_file(path)
    }

    fn register_php_files(&self, loader: &PhpFileLoader) {
        self.inner.register_php_files(loader);
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        self.inner.class_registry()
    }
}
