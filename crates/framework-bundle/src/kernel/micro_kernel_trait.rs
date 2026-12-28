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
//! container. `loadRoutes()` is the `kernel` service's method that the
//! `routing.loader.container` loader calls (`kernel::loadRoutes`); it
//! gives [`MicroKernelSubclass::configure_routes`] a `RoutingConfigurator`
//! over the resolver's PHP-file loader. A kernel without a file
//! ([`MicroKernelSubclass::file_name`] is `None`) skips the `attribute`
//! import of its own file. `loadRoutes()` gives the controllers that
//! point to the kernel object (`[$this, 'method']`, `$this->method(...)`
//! closures, the class of an invokable kernel) to the `kernel` service.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Kernel/MicroKernelTrait.php

use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::loader::{LoaderInterface, LoaderObject};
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
use symfony_routing::loader::configurator::RoutingConfigurator;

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

    /// `$kernel->$method($event, $eventName, $dispatcher)` for a kernel
    /// that listens to its container's events (one that implements
    /// `EventSubscriberInterface`); `None` for a method it does not have.
    fn call_listener(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _method: &str,
        _event: &mut dyn symfony_event_dispatcher::EventObject,
        _event_name: &str,
    ) -> Option<std::result::Result<(), symfony_http_kernel::exception::Throwable>> {
        None
    }

    /// The kernel's own public methods that run-time code calls on the
    /// `kernel` service (a service factory `[$this, 'method']`).
    fn methods(&self) -> Vec<String> {
        Vec::new()
    }

    /// `$kernel->$name(...$arguments)` for one of [`Self::methods`];
    /// `None` for a method it does not have.
    fn call_method(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        None
    }

    /// `__invoke(...)` of a kernel that is a console command (`#[AsCommand]`
    /// on an invokable kernel class): the command's code, given the
    /// input and output; `None` for a kernel without `__invoke()`.
    fn execute(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _input: &mut symfony_console::input::input::Input,
        _output: &mut dyn symfony_console::output::output::OutputInterface,
    ) -> Option<symfony_console::exception::Result<i64>> {
        None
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

    /// `configureRoutes($routes)`: by default, the trait's imports of
    /// `config/routes`, `config/routes.yaml` or `config/routes.php`,
    /// and the kernel file's `attribute` routes.
    fn configure_routes(
        &self,
        kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        micro::configure_routes(self, kernel, routes)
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
    /// autoloader finds both) unless it names them itself, and the
    /// component bundles that `FrameworkBundle` requires. When the kernel
    /// gives a class registry that declares `CacheBundle`, only the
    /// component bundles that the registry declares are added.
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
        // A registry that declares the bundle of the one component that
        // `FrameworkBundle` always needs lists the installed components.
        let bundle_classes = match inner.class_registry() {
            Some(registry)
                if registry
                    .class(symfony_cache::bundle::CACHE_BUNDLE)
                    .is_some() =>
            {
                FrameworkBundle::installed_component_bundles(bundle_classes, &registry)
            }
            _ => FrameworkBundle::component_bundles(bundle_classes),
        };
        symfony_console::command::command::register_code_resolver(kernel_command::<K>);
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

/// The code of the command a container makes of an invokable `kernel`
/// service (`Closure::fromCallable($kernel)` given to `setCode()`):
/// [`MicroKernelSubclass::execute`]. It holds the kernel weakly: the
/// kernel's container holds the command.
fn kernel_command<K: MicroKernelSubclass>(
    callable: &Value,
) -> Option<symfony_console::command::command::Code> {
    let closure = symfony_dependency_injection::closure::Closure::from_value(callable)?;
    let kernel = closure
        .callable()?
        .as_object()?
        .downcast_ref::<MicroAppKernel<K>>()?
        .arc()
        .ok()?;
    let class = kernel.subclass().subclass().inner.class().to_owned();
    let kernel = Arc::downgrade(&kernel);
    Some(symfony_console::command::command::Code::closure(
        move |input, output| {
            let undefined = || symfony_console::exception::ConsoleError::Other {
                class: "Error".to_owned(),
                message: format!("Call to undefined method {class}::__invoke()"),
            };
            let kernel = kernel.upgrade().ok_or_else(undefined)?;
            kernel
                .subclass()
                .subclass()
                .inner
                .execute(&kernel, input, output)
                .unwrap_or_else(|| Err(undefined()))
        },
    ))
}

/// What `MicroKernelTrait` gives a kernel, for an override to call.
pub mod micro {
    use std::any::Any;
    use std::sync::Arc as RcArc;

    use symfony_config::Error as ConfigError;
    use symfony_config::resource::FileExistenceResource;
    use symfony_http_kernel::bundle::BundleAdapter;
    use symfony_routing::loader::configurator::{ErrorSlot, RoutingConfigurator};
    use symfony_routing::route_collection::{RouteCollection, RouteCollectionObject};

    /// `configureRoutes($routes)` of the trait.
    ///
    /// # Errors
    ///
    /// An import fails.
    pub fn configure_routes<K: MicroKernelSubclass>(
        subclass: &K,
        kernel: &MicroAppKernel<K>,
        routes: &RoutingConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        let config_dir = symfony_dependency_injection::kernel::KernelSubclass::get_config_dir(
            kernel.subclass(),
            kernel,
        )
        .map_err(|e| config_error(&e))?;
        let pattern_dir = config_dir
            .strip_suffix("/config")
            .map_or_else(|| config_dir.clone(), |base| format!("{base}/{{config}}"));
        let environment = kernel.environment();

        drop(routes.import(
            format!("{pattern_dir}/{{routes}}/{environment}/*.{{php,yaml}}"),
            None,
            false,
            &Value::Null,
        )?);
        drop(routes.import(
            format!("{pattern_dir}/{{routes}}/*.{{php,yaml}}"),
            None,
            false,
            &Value::Null,
        )?);

        if symfony_finder::fs::is_file(format!("{config_dir}/routes.yaml").as_bytes()) {
            drop(routes.import(
                format!("{pattern_dir}/routes.yaml"),
                None,
                false,
                &Value::Null,
            )?);
        } else {
            drop(routes.import(
                format!("{pattern_dir}/{{routes}}.php"),
                None,
                false,
                &Value::Null,
            )?);
        }

        if let Some(file_name) = subclass.file_name().filter(|f| !f.is_empty()) {
            drop(routes.import(file_name, Some("attribute"), false, &Value::Null)?);
        }
        Ok(())
    }

    fn config_error(error: &symfony_dependency_injection::Error) -> ConfigError {
        ConfigError::new(
            symfony_config::Class::Other {
                class: error.class(),
                exception: true,
            },
            error.message(),
        )
    }

    /// `loadRoutes($loader)`: the collection `configureRoutes()` fills
    /// through the PHP-file loader the resolver gives for the kernel
    /// file. A kernel without a file stands for
    /// `<project dir>/<short class name>.php`, as a class at the project
    /// root would be.
    ///
    /// # Errors
    ///
    /// No loader resolves the kernel file, or `configureRoutes()` fails.
    pub fn load_routes<K: MicroKernelSubclass>(
        subclass: &K,
        kernel: &MicroAppKernel<K>,
        loader: &RcArc<dyn LoaderInterface>,
    ) -> std::result::Result<RcArc<RouteCollectionObject>, ConfigError> {
        let file = if let Some(file) = subclass.file_name().filter(|f| !f.is_empty()) {
            file
        } else {
            let class = subclass.class();
            let short = class.rsplit('\\').next().unwrap_or(class);
            format!(
                "{}/{short}.php",
                kernel.project_dir().map_err(|e| config_error(&e))?
            )
        };
        let kernel_loader = loader
            .get_resolver()?
            .resolve(&Value::from(file.as_str()), Some(b"php"))
            .ok_or_else(|| {
                ConfigError::new(
                    symfony_config::Class::Error,
                    "Call to a member function setCurrentDir() on false",
                )
            })?;
        let current_dir = php2rs_compatibility_tools::value::path::dirname_str(&file);
        if let Some(file_loader) = kernel_loader.as_file_loader() {
            file_loader.set_current_dir(current_dir.as_bytes());
        }
        let collection = RouteCollectionObject::new(RouteCollection::new());
        let config_dir = symfony_dependency_injection::kernel::KernelSubclass::get_config_dir(
            kernel.subclass(),
            kernel,
        )
        .map_err(|e| config_error(&e))?;
        collection
            .lock()
            .add_resource(Arc::new(FileExistenceResource::new(
                format!("{config_dir}/routes.yaml").as_bytes(),
            )));

        let errors = ErrorSlot::default();
        {
            let routes = RoutingConfigurator::new(
                RcArc::clone(&collection),
                kernel_loader,
                file.as_bytes(),
                file.as_bytes(),
                Some(kernel.environment()),
                errors.clone(),
            );
            subclass.configure_routes(kernel, &routes)?;
        }
        if let Some(error) = errors.take() {
            return Err(error);
        }

        rewrite_kernel_controllers(subclass, kernel, &collection)?;

        Ok(collection)
    }

    /// The controllers that point to the kernel object, given to the
    /// `kernel` service: `[$this, 'method']` becomes `['kernel',
    /// 'method']`, a closure bound to `$this` that is not anonymous
    /// (`$this->method(...)`) `['kernel', $name]`, and the kernel's class
    /// for a kernel with `__invoke()` `'kernel'`.
    fn rewrite_kernel_controllers<K: MicroKernelSubclass>(
        subclass: &K,
        kernel: &MicroAppKernel<K>,
        collection: &RcArc<RouteCollectionObject>,
    ) -> std::result::Result<(), ConfigError> {
        let this = kernel.to_value().map_err(|e| config_error(&e))?;
        let class = subclass.class();
        let invokable = subclass.class_registry().is_some_and(|classes| {
            classes
                .class(class)
                .is_some_and(|metadata| classes.find_method(&metadata, "__invoke").is_some())
        });
        let mut routes = collection.lock();
        let mut rewrites = Vec::new();
        for (name, route) in routes.all() {
            let Some(controller) = route.default_value(b"_controller") else {
                continue;
            };
            let rewritten = match controller {
                Value::Array(callable)
                    if callable.len() == 2
                        && callable.keys().eq([&Key::Int(0), &Key::Int(1)])
                        && callable
                            .get(&Key::Int(0))
                            .is_some_and(|o| o.identical(&this)) =>
                {
                    let method = callable.get(&Key::Int(1)).cloned().unwrap_or_default();
                    Some(Value::Array(php_array!["kernel", method]))
                }
                Value::Object(object) => object
                    .downcast_ref::<symfony_http_kernel::controller_resolver::ClosureObject>()
                    .filter(|closure| {
                        !closure.is_anonymous()
                            && closure.closure_this().is_some_and(|t| t.identical(&this))
                    })
                    .map(|closure| Value::Array(php_array!["kernel", closure.name()])),
                Value::String(controller)
                    if invokable && controller.as_bytes() == class.as_bytes() =>
                {
                    Some(Value::from("kernel"))
                }
                _ => None,
            };
            if let Some(rewritten) = rewritten {
                rewrites.push((name.clone(), rewritten));
            }
        }
        for (name, controller) in rewrites {
            if let Some(route) = routes
                .get_mut(name.as_bytes())
                .map_err(symfony_routing::loader::config_error)?
            {
                route
                    .set_default(b"_controller", controller)
                    .map_err(symfony_routing::loader::config_error)?;
            }
        }
        Ok(())
    }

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
            let adapter = bundle
                .as_any()
                .and_then(<dyn Any>::downcast_ref::<BundleAdapter>);
            if let Some(adapter) = adapter
                && let Some(Value::Array(bundles)) =
                    parameters.get_mut(&Key::from("kernel.bundles"))
            {
                bundles.insert(
                    name.clone(),
                    Value::from(adapter.get_inner_bundle().class()),
                );
            }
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

    fn methods(&self) -> Vec<String> {
        let mut methods = vec!["loadRoutes".to_owned()];
        methods.extend(self.inner.methods());
        methods
    }

    fn call_listener(
        &self,
        kernel: &AppKernel<Self>,
        method: &str,
        event: &mut dyn symfony_event_dispatcher::EventObject,
        event_name: &str,
    ) -> Option<std::result::Result<(), symfony_http_kernel::exception::Throwable>> {
        self.inner.call_listener(kernel, method, event, event_name)
    }

    fn call_method(
        &self,
        kernel: &AppKernel<Self>,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("loadRoutes") {
            return self.inner.call_method(kernel, name, arguments);
        }
        let argument = arguments.first().cloned().unwrap_or_default();
        let Some(loader) = LoaderObject::of(&argument) else {
            return Some(Err(Thrown::new(
                "TypeError",
                format!(
                    "{}::loadRoutes(): Argument #1 ($loader) must be of type Symfony\\Component\\Config\\Loader\\LoaderInterface, {} given",
                    self.inner.class(),
                    argument.debug_type()
                ),
                0,
            )));
        };
        Some(
            micro::load_routes(&self.inner, kernel, &loader)
                .map(|collection| collection.to_value())
                .map_err(|e| {
                    Thrown::new(
                        e.class().name(),
                        String::from_utf8_lossy(e.get_message()).into_owned(),
                        e.get_code(),
                    )
                }),
        )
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
