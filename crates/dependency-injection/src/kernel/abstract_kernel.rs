//! Port of Symfony\Component\DependencyInjection\Kernel\AbstractKernel.php:
//! the base of DI-powered applications (properties, the boot and shutdown
//! lifecycle, the public API); `KernelTrait` (`kernel_trait.rs`) builds
//! the container.
//!
//! A PHP kernel is a subclass of `AbstractKernel` that uses `KernelTrait`
//! and overrides some of their methods. Here the subclass is a type that
//! implements [`KernelSubclass`], whose methods default to upstream's,
//! wrapped in an [`AbstractKernel`]. The kernel is shared
//! (`Arc<AbstractKernel<K>>`) and is a PHP object, so that the container
//! holds it as its `kernel` service.
//!
//! `$_ENV`, `$_SERVER` and `putenv()` are the kernel's [`Globals`]
//! (process globals cannot be changed without `unsafe`); they start as
//! the process's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Kernel/AbstractKernel.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::loader::LoaderInterface;
use symfony_dotenv::Globals;

use crate::class_metadata::ClassRegistry;
use crate::container_builder::ContainerBuilder;
use crate::container_interface::ContainerInterface;
use crate::exception::{Error, ErrorKind, Result};
use crate::kernel::{BundleInterface, BundleObject, KernelInterface, RequiredBundle};
use crate::loader::configurator::ContainerConfigurator;
use crate::loader::{PhpFileLoader, SharedContainer};

/// A PHP exception of the global namespace (`\LogicException`, ...).
pub(crate) fn global(class: &str, message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Other(class.to_owned()), message.into())
}

type BundleConstructor = dyn Fn() -> Arc<dyn BundleInterface> + Send + Sync;

/// The bundle classes a kernel can instantiate by name (`new $class()`),
/// with their `#[RequiredBundle]` attributes: the Rust side of
/// `class_exists($class)`, `new \ReflectionClass($class)` and `new
/// $class()` for bundles.
#[derive(Default, Clone)]
pub struct BundleClasses {
    classes: Vec<(String, Vec<RequiredBundle>, Arc<BundleConstructor>)>,
}

impl fmt::Debug for BundleClasses {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.classes.iter().map(|(class, ..)| class))
            .finish()
    }
}

impl BundleClasses {
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares the bundle class `class`, created by `new`.
    #[must_use]
    pub fn with(
        mut self,
        class: &str,
        required: Vec<RequiredBundle>,
        new: impl Fn() -> Arc<dyn BundleInterface> + Send + Sync + 'static,
    ) -> Self {
        self.classes.push((
            class.trim_start_matches('\\').to_owned(),
            required,
            Arc::new(new),
        ));
        self
    }

    fn find(&self, class: &str) -> Option<&(String, Vec<RequiredBundle>, Arc<BundleConstructor>)> {
        let class = class.trim_start_matches('\\');
        self.classes
            .iter()
            .find(|(c, ..)| c.eq_ignore_ascii_case(class))
    }

    /// `class_exists($class)`.
    pub fn exists(&self, class: &str) -> bool {
        self.find(class).is_some()
    }

    /// The class's `#[RequiredBundle]` attributes.
    pub fn required(&self, class: &str) -> Vec<RequiredBundle> {
        self.find(class)
            .map_or_default(|(_, required, _)| required.clone())
    }

    /// `new $class()`, or PHP's `Error` when the class does not exist.
    pub fn instantiate(&self, class: &str) -> Result<Arc<dyn BundleInterface>> {
        match self.find(class) {
            Some((.., new)) => Ok(new()),
            None => Err(global(
                "Error",
                format!("Class \"{}\" not found", class.trim_start_matches('\\')),
            )),
        }
    }
}

/// The methods a kernel subclass may override; each defaults to
/// upstream's (`AbstractKernel`'s, or the `KernelTrait` one), which the
/// override can still call on the kernel (`parent_*()`, `do_*()`).
pub trait KernelSubclass: Send + Sync + Sized + 'static {
    /// `static::class`.
    fn class(&self) -> &str;

    /// `(new \ReflectionObject($this))->getFileName()`: the file that
    /// declares the class, if any.
    fn file_name(&self) -> Option<String> {
        None
    }

    /// `$this instanceof $class` for a parent class or an interface of
    /// the subclass beyond `AbstractKernel`'s own.
    fn instance_of(&self, _class: &str) -> bool {
        false
    }

    /// The subclass's own public methods, beyond the kernel's, for
    /// run-time code handed the `kernel` service.
    fn methods(&self) -> Vec<String> {
        Vec::new()
    }

    /// `$kernel->$name(...$arguments)` for one of [`Self::methods`]
    /// (`MicroKernelTrait::loadRoutes()`, which the `routing.loader.container`
    /// loader calls); `None` for another name.
    fn call_method(
        &self,
        _kernel: &AbstractKernel<Self>,
        _name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        None
    }

    /// `boot()`.
    fn boot(&self, kernel: &AbstractKernel<Self>) -> Result<()> {
        kernel.parent_boot()
    }

    /// `shutdown()`.
    fn shutdown(&self, kernel: &AbstractKernel<Self>) -> Result<()> {
        kernel.parent_shutdown()
    }

    /// `getBundles()`.
    fn get_bundles(
        &self,
        kernel: &AbstractKernel<Self>,
    ) -> Vec<(String, Arc<dyn BundleInterface>)> {
        kernel.bundles()
    }

    /// `getBundle($name)`.
    fn get_bundle(
        &self,
        kernel: &AbstractKernel<Self>,
        name: &str,
    ) -> Result<Arc<dyn BundleInterface>> {
        kernel.bundle(name)
    }

    /// `instantiateBundle($class)`: creates a bundle of the kernel's
    /// bundle classes that is not one of its bundles yet
    /// ([`AbstractKernel::set_bundle_classes`]).
    fn instantiate_bundle(
        &self,
        _kernel: &AbstractKernel<Self>,
        class: &str,
    ) -> Result<Arc<dyn BundleInterface>> {
        self.bundle_classes().instantiate(class)
    }

    /// `getProjectDir()`.
    fn get_project_dir(&self, kernel: &AbstractKernel<Self>) -> Result<String> {
        kernel.parent_get_project_dir()
    }

    /// `getCacheDir()`.
    fn get_cache_dir(&self, kernel: &AbstractKernel<Self>) -> Result<String> {
        kernel.do_get_cache_dir()
    }

    /// `getConfigDir()`.
    fn get_config_dir(&self, kernel: &AbstractKernel<Self>) -> Result<String> {
        kernel.do_get_config_dir()
    }

    /// `getBuildDir()`.
    fn get_build_dir(&self, kernel: &AbstractKernel<Self>) -> Result<String> {
        kernel.do_get_build_dir()
    }

    /// `getShareDir()`.
    fn get_share_dir(&self, kernel: &AbstractKernel<Self>) -> Result<Option<String>> {
        kernel.do_get_share_dir()
    }

    /// `getLogDir()`.
    fn get_log_dir(&self, kernel: &AbstractKernel<Self>) -> Result<Option<String>> {
        kernel.do_get_log_dir()
    }

    /// `initializeBundles()`.
    fn initialize_bundles(&self, kernel: &AbstractKernel<Self>) -> Result<()> {
        kernel.do_initialize_bundles()
    }

    /// `initializeContainer()`.
    fn initialize_container(&self, kernel: &AbstractKernel<Self>) -> Result<()> {
        kernel.do_initialize_container()
    }

    /// `build($container)`: registers compiler passes and changes the
    /// container while it is built.
    fn build(
        &self,
        _kernel: &AbstractKernel<Self>,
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

    /// `configureContainer(ContainerConfigurator $container,
    /// LoaderInterface $loader, ContainerBuilder $builder)`.
    fn configure_container(
        &self,
        kernel: &AbstractKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        kernel.do_configure_container(container)
    }

    /// `getBundlesDefinition()`: bundle classes to the environments they
    /// are enabled in.
    fn get_bundles_definition(
        &self,
        kernel: &AbstractKernel<Self>,
    ) -> Result<Vec<(String, PhpArray)>> {
        kernel.do_get_bundles_definition()
    }

    /// `registerBundles()`.
    fn register_bundles(
        &self,
        kernel: &AbstractKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        kernel.do_register_bundles()
    }

    /// `getEffectiveBuildDir()`: where the container is built.
    fn get_effective_build_dir(&self, kernel: &AbstractKernel<Self>) -> Result<String> {
        kernel.do_get_effective_build_dir()
    }

    /// `registerContainerConfiguration($loader)`: configures the
    /// container being built, through `loader`.
    fn register_container_configuration(
        &self,
        kernel: &AbstractKernel<Self>,
        container: &SharedContainer,
        loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        kernel.do_register_container_configuration(container, loader)
    }

    /// `getAllowedEnvs()`.
    fn get_allowed_envs(&self) -> Vec<String> {
        Vec::new()
    }

    /// `getKernelParameters()`.
    fn get_kernel_parameters(&self, kernel: &AbstractKernel<Self>) -> Result<PhpArray> {
        kernel.do_get_kernel_parameters()
    }

    /// `getContainerClass()`.
    fn get_container_class(&self, kernel: &AbstractKernel<Self>) -> Result<String> {
        kernel.do_get_container_class()
    }

    /// `$this` as the container's extension, for a kernel that implements
    /// `ExtensionInterface` (`getContainerBuilder()` registers it).
    fn extension(
        &self,
        _kernel: &AbstractKernel<Self>,
    ) -> Option<Arc<dyn crate::extension::ExtensionInterface>> {
        None
    }

    /// `$this` as a compiler pass, for a kernel that implements
    /// `CompilerPassInterface` (`getContainerBuilder()` adds it before
    /// optimization, priority -10000).
    fn compiler_pass(&self, _kernel: &AbstractKernel<Self>) -> Option<crate::compiler::Pass> {
        None
    }

    /// The bundle classes `config/bundles.php` and `#[RequiredBundle]`
    /// name.
    fn bundle_classes(&self) -> &BundleClasses {
        static NONE: OnceLock<BundleClasses> = OnceLock::new();
        NONE.get_or_init(BundleClasses::new)
    }

    /// What `require $path` of `config/bundles.php` returns: the Rust
    /// port of that file, or `None` when there is none.
    fn bundles_file(&self, _path: &str) -> Option<PhpArray> {
        None
    }

    /// Registers the Rust ports of the PHP configuration files the
    /// container loads (`PhpFileLoader::register()`), on each PHP loader
    /// the kernel creates.
    fn register_php_files(&self, _loader: &PhpFileLoader) {}

    /// The classes the container reflects and creates services from.
    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        None
    }
}

/// What a kernel changes as it runs.
#[derive(Default)]
pub(crate) struct State {
    /// `$bundles`.
    pub(crate) bundles: Vec<(String, Arc<dyn BundleInterface>)>,
    /// `$container`.
    pub(crate) container: Option<Arc<dyn ContainerInterface>>,
    /// `$booted`.
    pub(crate) booted: bool,
    /// `$startTime`.
    pub(crate) start_time: Option<f64>,
    /// `$bundleClasses`: the class of every registered bundle by name, in
    /// registration order; those missing from `$bundles` are created on
    /// demand.
    pub(crate) bundle_classes: Vec<(String, String)>,
    /// What `$cachePath` is in PHP: the container that this kernel built,
    /// by its class and its directory, for the next `boot()`.
    pub(crate) built: Option<Built>,
}

/// A container that the kernel built and compiled: nothing makes a service
/// with this one, each `boot()` takes a new one of it.
pub(crate) struct Built {
    pub(crate) class: String,
    pub(crate) dir: String,
    pub(crate) container: ContainerBuilder,
}

/// `abstract class AbstractKernel` (with `KernelTrait`), over the
/// subclass `K`.
pub struct AbstractKernel<K> {
    subclass: K,
    environment: String,
    debug: bool,
    project_dir: OnceLock<String>,
    state: Mutex<State>,
    globals: Arc<Mutex<Globals>>,
    this: Weak<Self>,
}

impl<K: KernelSubclass> fmt::Debug for AbstractKernel<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(self.subclass.class())
            .field("environment", &self.environment)
            .field("debug", &self.debug)
            .finish_non_exhaustive()
    }
}

/// `microtime(true)`.
fn microtime() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

impl<K: KernelSubclass> AbstractKernel<K> {
    /// `new static($environment, $debug)`, with the process's globals.
    pub fn new(environment: &str, debug: bool, subclass: K) -> Result<Arc<Self>> {
        Self::with_globals(
            environment,
            debug,
            subclass,
            Arc::new(Mutex::new(Globals::from_process(true))),
        )
    }

    /// `new static($environment, $debug)`, reading and writing `globals`.
    pub fn with_globals(
        environment: &str,
        debug: bool,
        subclass: K,
        globals: Arc<Mutex<Globals>>,
    ) -> Result<Arc<Self>> {
        if environment.is_empty() {
            return Err(global(
                "InvalidArgumentException",
                format!(
                    "Invalid environment provided to \"{}\": the environment cannot be empty.",
                    subclass.class()
                ),
            ));
        }
        Ok(Arc::new_cyclic(|this| Self {
            subclass,
            environment: environment.to_owned(),
            debug,
            project_dir: OnceLock::new(),
            state: Mutex::new(State::default()),
            globals,
            this: this.clone(),
        }))
    }

    /// The subclass.
    pub fn subclass(&self) -> &K {
        &self.subclass
    }

    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$_ENV`, `$_SERVER` and `putenv()`, as the kernel sees them.
    pub fn globals(&self) -> MutexGuard<'_, Globals> {
        self.globals.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The kernel's globals, shared.
    pub fn globals_handle(&self) -> Arc<Mutex<Globals>> {
        Arc::clone(&self.globals)
    }

    /// The kernel as a shared handle.
    pub fn arc(&self) -> Result<Arc<Self>> {
        self.this
            .upgrade()
            .ok_or_else(|| global("LogicException", "The kernel is being dropped."))
    }

    /// `$this` as a PHP value.
    pub fn to_value(&self) -> Result<Value> {
        let this: Arc<dyn PhpObject> = self.arc()?;
        Ok(Value::Object(this))
    }

    /// `$this->booted`.
    pub fn is_booted(&self) -> bool {
        self.state().booted
    }

    /// `clone $kernel`: the same subclass, environment, debug flag,
    /// project dir and bundles, not booted, without a container.
    pub fn try_clone(&self) -> Arc<Self>
    where
        K: Clone,
    {
        let state = self.state();
        Arc::new_cyclic(|this| Self {
            subclass: self.subclass.clone(),
            environment: self.environment.clone(),
            debug: self.debug,
            project_dir: self.project_dir.clone(),
            state: Mutex::new(State {
                bundles: state.bundles.clone(),
                container: None,
                booted: false,
                start_time: None,
                bundle_classes: state.bundle_classes.clone(),
                built: None,
            }),
            globals: self.globals.clone(),
            this: this.clone(),
        })
    }

    /// `$this->booted = $booted`.
    pub fn set_booted(&self, booted: bool) {
        self.state().booted = booted;
    }

    /// `$this->startTime = microtime(true)`.
    pub fn reset_start_time(&self) {
        self.state().start_time = Some(microtime());
    }

    /// `$this->container`: `None` before the container is initialized.
    pub fn container_if_set(&self) -> Option<Arc<dyn ContainerInterface>> {
        self.state().container.clone()
    }

    /// `$this->bundles = $bundles`, leaving the bundle classes
    /// `initializeBundles()` recorded.
    pub fn replace_bundles(&self, bundles: Vec<(String, Arc<dyn BundleInterface>)>) {
        self.state().bundles = bundles;
    }

    /// `$this->bundles`: the bundles that exist now, without those that
    /// only have a class.
    pub fn loaded_bundles(&self) -> Vec<(String, Arc<dyn BundleInterface>)> {
        self.state().bundles.clone()
    }

    /// `$this->bundleClasses = $bundleClasses`: the bundle classes by
    /// name.
    pub fn set_bundle_classes(&self, bundle_classes: Vec<(String, String)>) {
        self.state().bundle_classes = bundle_classes;
    }

    /// `$this->container = $container`.
    pub fn set_container(&self, container: Option<Arc<dyn ContainerInterface>>) {
        self.state().container = container;
    }

    /// `boot()`.
    pub fn parent_boot(&self) -> Result<()> {
        if self.state().booted {
            return Ok(());
        }

        if self.debug {
            self.state().start_time = Some(microtime());
        }

        if self.debug {
            let mut globals = self.globals();
            let shell_verbosity = Key::from("SHELL_VERBOSITY");
            if globals.env.get(&shell_verbosity).is_none()
                && globals.server.get(&shell_verbosity).is_none()
            {
                globals.putenv(b"SHELL_VERBOSITY=3");
                globals.env.insert(shell_verbosity.clone(), Value::from(3));
                globals.server.insert(shell_verbosity, Value::from(3));
            }
        }

        self.subclass.initialize_bundles(self)?;

        if self.state().container.is_none() {
            self.subclass.initialize_container(self)?;
        }

        let (bundles, container) = {
            let state = self.state();
            (state.bundles.clone(), state.container.clone())
        };
        for (_, bundle) in bundles {
            bundle.set_container(container.clone());
            bundle.boot()?;
        }

        self.state().booted = true;
        Ok(())
    }

    /// `shutdown()`.
    pub fn parent_shutdown(&self) -> Result<()> {
        let bundles = {
            let mut state = self.state();
            if !state.booted {
                return Ok(());
            }
            state.booted = false;
            state.bundles.clone()
        };

        for (_, bundle) in bundles {
            bundle.shutdown()?;
            bundle.set_container(None);
        }

        // the container is still the kernel's while it is reset
        let container = self.state().container.clone();
        let result = container.map_or(Ok(()), |container| container.shutdown());
        self.state().container = None;
        result
    }

    /// `getBundles()`. A bundle class that cannot be created (PHP's
    /// "Class not found" error) is not in the list.
    pub fn bundles(&self) -> Vec<(String, Arc<dyn BundleInterface>)> {
        let missing: Vec<String> = {
            let state = self.state();
            if state.bundles.len() >= state.bundle_classes.len() {
                return state.bundles.clone();
            }
            state
                .bundle_classes
                .iter()
                .map(|(name, _)| name)
                .filter(|name| !state.bundles.iter().any(|(n, _)| n == *name))
                .cloned()
                .collect()
        };
        for name in missing {
            let _ = self.load_bundle(&name);
        }

        // array_replace($this->bundleClasses, $this->bundles)
        let mut state = self.state();
        let State {
            bundles,
            bundle_classes,
            ..
        } = &mut *state;
        let position = |name: &str| bundle_classes.iter().position(|(n, _)| n == name);
        bundles.sort_by_key(|(name, _)| position(name).unwrap_or(usize::MAX));
        bundles.clone()
    }

    /// `loadBundle($name)`; `None` for a name that has no class.
    fn load_bundle(&self, name: &str) -> Option<Result<Arc<dyn BundleInterface>>> {
        let class = self
            .state()
            .bundle_classes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, class)| class.clone())?;
        let bundle = match self.subclass.instantiate_bundle(self, &class) {
            Ok(bundle) => bundle,
            Err(e) => return Some(Err(e)),
        };

        let container = self.state().container.clone();
        if container.is_some() {
            bundle.set_container(container);
        }

        self.state()
            .bundles
            .push((name.to_owned(), Arc::clone(&bundle)));
        Some(Ok(bundle))
    }

    /// `getBundle($name)`.
    pub fn bundle(&self, name: &str) -> Result<Arc<dyn BundleInterface>> {
        let bundle = self
            .state()
            .bundles
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, bundle)| bundle.clone());
        if let Some(bundle) = bundle {
            return Ok(bundle);
        }

        self.load_bundle(name).unwrap_or_else(|| {
            Err(global(
                "InvalidArgumentException",
                format!(
                    "Bundle \"{name}\" does not exist or it is not enabled. Maybe you forgot to add it in the \"registerBundles()\" method of your \"{}.php\" file?",
                    self.subclass.class()
                ),
            ))
        })
    }

    /// `locateResource($name)`.
    pub fn parent_locate_resource(&self, name: &str) -> Result<String> {
        if !name.starts_with('@') {
            return Err(global(
                "InvalidArgumentException",
                format!("A resource name must start with @ (\"{name}\" given)."),
            ));
        }

        if name.contains("..") {
            return Err(global(
                "RuntimeException",
                format!("File name \"{name}\" contains invalid characters (..)."),
            ));
        }

        let bundle_name = &name[1..];
        let (bundle_name, path) = bundle_name.split_once('/').unwrap_or((bundle_name, ""));

        let bundle = self.subclass.get_bundle(self, bundle_name)?;
        let file = format!("{}/{path}", bundle.get_path());
        if symfony_finder::fs::file_exists(file.as_bytes()) {
            return Ok(file);
        }

        Err(global(
            "InvalidArgumentException",
            format!("Unable to find file \"{name}\"."),
        ))
    }

    /// `getEnvironment()`.
    pub fn environment(&self) -> &str {
        &self.environment
    }

    /// `isDebug()`.
    pub fn debug(&self) -> bool {
        self.debug
    }

    /// `getProjectDir()`: the directory of the class file's nearest
    /// `composer.json`, or the class file's own directory.
    pub fn parent_get_project_dir(&self) -> Result<String> {
        if let Some(dir) = self.project_dir.get() {
            return Ok(dir.clone());
        }
        let file = self
            .subclass
            .file_name()
            .filter(|file| symfony_finder::fs::is_file(file.as_bytes()));
        let Some(file) = file else {
            return Err(global(
                "LogicException",
                format!(
                    "Cannot auto-detect project dir for kernel of class \"{}\".",
                    self.subclass.class()
                ),
            ));
        };
        let root_dir = php2rs_compatibility_tools::value::path::dirname_str(&file);
        let mut dir = root_dir.clone();
        let found = loop {
            if symfony_finder::fs::is_file(format!("{dir}/composer.json").as_bytes()) {
                break dir;
            }
            let parent = php2rs_compatibility_tools::value::path::dirname_str(&dir);
            if parent == dir {
                break root_dir;
            }
            dir = parent;
        };
        Ok(self.project_dir.get_or_init(|| found).clone())
    }

    /// `getProjectDir()`, as the subclass answers it.
    pub fn project_dir(&self) -> Result<String> {
        self.subclass.get_project_dir(self)
    }

    /// `getContainer()`.
    pub fn container(&self) -> Result<Arc<dyn ContainerInterface>> {
        self.state().container.clone().ok_or_else(|| {
            global(
                "LogicException",
                "Cannot retrieve the container from a non-booted kernel.",
            )
        })
    }

    /// `getStartTime()`.
    pub fn start_time(&self) -> f64 {
        let start_time = self.state().start_time;
        match start_time {
            Some(time) if self.debug => time,
            _ => f64::NEG_INFINITY,
        }
    }

    /// `__serialize()`.
    pub fn serialize(&self) -> PhpArray {
        let mut data = PhpArray::new();
        data.insert(
            Key::from("environment"),
            Value::from(self.environment.as_str()),
        );
        data.insert(Key::from("debug"), Value::Bool(self.debug));
        data
    }

    /// `__unserialize($data)`: a new kernel of the subclass `subclass`.
    pub fn unserialize(data: &PhpArray, subclass: K) -> Result<Arc<Self>> {
        let field = |name: &str| {
            data.get(&Key::from(name))
                .or_else(|| data.get(&Key::from(format!("\0*\0{name}").as_str())))
                .cloned()
                .unwrap_or_default()
        };
        let environment = field("environment");
        let debug = field("debug");
        if matches!(environment, Value::Object(_)) || matches!(debug, Value::Object(_)) {
            return Err(global(
                "BadMethodCallException",
                "Cannot unserialize Symfony\\Component\\DependencyInjection\\Kernel\\AbstractKernel",
            ));
        }
        let environment = environment
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned());
        Self::new(&environment, debug.is_truthy(), subclass)
    }
}

impl<K: KernelSubclass> PhpObject for AbstractKernel<K> {
    fn class(&self) -> &str {
        self.subclass.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            "Symfony\\Component\\DependencyInjection\\Kernel\\AbstractKernel",
            "Symfony\\Component\\DependencyInjection\\Kernel\\KernelInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
            || self.subclass.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        [
            "getBundles",
            "getBundle",
            "getEnvironment",
            "isDebug",
            "getProjectDir",
            "getCacheDir",
            "getBuildDir",
            "getShareDir",
            "getLogDir",
            "getStartTime",
            "getContainer",
            "locateResource",
        ]
        .map(str::to_owned)
        .into_iter()
        .chain(self.subclass.methods())
        .collect()
    }

    /// The `KernelInterface` getters, for run-time code that is handed
    /// the `kernel` service (`TemplateIterator` calls `getBundles()`).
    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        let optional = |dir: Option<String>| dir.map_or(Value::Null, Value::from);
        let value = match name.to_ascii_lowercase().as_str() {
            "getbundles" => {
                let mut bundles = PhpArray::new();
                for (name, bundle) in self.get_bundles() {
                    bundles.insert(Key::from(name), BundleObject::into_value(bundle));
                }
                Value::Array(bundles)
            }
            "getbundle" => {
                let name = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                match self.get_bundle(&name) {
                    Ok(bundle) => BundleObject::into_value(bundle),
                    Err(e) => {
                        return Some(Err(php2rs_compatibility_tools::value::value::Thrown::new(
                            e.class(),
                            e.message(),
                            e.code(),
                        )));
                    }
                }
            }
            "getenvironment" => Value::from(self.get_environment()),
            "isdebug" => Value::Bool(self.is_debug()),
            "getprojectdir" => Value::from(self.get_project_dir()),
            "getcachedir" => Value::from(self.get_cache_dir()),
            "getbuilddir" => Value::from(self.get_build_dir()),
            "getsharedir" => optional(self.get_share_dir()),
            "getlogdir" => optional(self.get_log_dir()),
            "getstarttime" => Value::Float(self.get_start_time()),
            "locateresource" => {
                let name = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                match KernelInterface::locate_resource(self, &name) {
                    Ok(path) => Value::from(path),
                    Err(e) => {
                        return Some(Err(php2rs_compatibility_tools::value::value::Thrown::new(
                            e.class(),
                            e.message(),
                            e.code(),
                        )));
                    }
                }
            }
            "getcontainer" => match self.container() {
                Ok(container) => container.as_container().map_or(
                    Value::Null,
                    crate::container_interface::ContainerProtected::to_value,
                ),
                Err(e) => {
                    return Some(Err(php2rs_compatibility_tools::value::value::Thrown::new(
                        e.class(),
                        e.message(),
                        e.code(),
                    )));
                }
            },
            _ => return self.subclass.call_method(self, name, arguments),
        };
        Some(Ok(value))
    }
}

impl<K: KernelSubclass> KernelInterface for AbstractKernel<K> {
    fn boot(&self) -> Result<()> {
        self.subclass.boot(self)
    }

    fn shutdown(&self) -> Result<()> {
        self.subclass.shutdown(self)
    }

    fn get_bundles(&self) -> Vec<(String, Arc<dyn BundleInterface>)> {
        self.subclass.get_bundles(self)
    }

    fn get_bundle(&self, name: &str) -> Result<Arc<dyn BundleInterface>> {
        self.subclass.get_bundle(self, name)
    }

    fn locate_resource(&self, name: &str) -> Result<String> {
        self.parent_locate_resource(name)
    }

    fn get_environment(&self) -> String {
        self.environment.clone()
    }

    fn is_debug(&self) -> bool {
        self.debug
    }

    fn get_container(&self) -> Result<Arc<dyn ContainerInterface>> {
        self.container()
    }

    fn get_start_time(&self) -> f64 {
        self.start_time()
    }

    fn object(&self) -> Option<Value> {
        self.to_value().ok()
    }

    fn server_value(&self, name: &str) -> Option<Value> {
        self.globals()
            .server
            .get(&Key::from(name))
            .filter(|v| !matches!(v, Value::Null))
            .cloned()
    }

    fn get_project_dir(&self) -> String {
        self.project_dir().unwrap_or_default()
    }

    fn get_cache_dir(&self) -> String {
        self.subclass.get_cache_dir(self).unwrap_or_default()
    }

    fn get_build_dir(&self) -> String {
        self.subclass.get_build_dir(self).unwrap_or_default()
    }

    fn get_share_dir(&self) -> Option<String> {
        self.subclass.get_share_dir(self).ok().flatten()
    }

    fn get_log_dir(&self) -> Option<String> {
        self.subclass.get_log_dir(self).ok().flatten()
    }

    fn as_extension(&self) -> Option<Arc<dyn crate::extension::ExtensionInterface>> {
        self.subclass.extension(self)
    }

    fn initialize_bundles(&self) -> Option<Result<()>> {
        Some(self.subclass.initialize_bundles(self))
    }

    /// The container reads env vars from the kernel's `$_ENV` and
    /// `$_SERVER`, as a fresh `EnvVarProcessor` does.
    fn build_container(&self) -> Option<Result<SharedContainer>> {
        Some(Self::build_container(self).inspect(|container| {
            crate::loader::lock(container).set_env_var_resolver(Arc::new(
                crate::container_builder::GlobalsEnvVarResolver(self.globals_handle()),
            ));
        }))
    }
}
