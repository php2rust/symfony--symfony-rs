//! Port of Symfony\Component\HttpKernel\Kernel.php, KernelInterface.php and
//! RebootableInterface.php: the `DependencyInjection` component's kernel
//! that handles requests through its container's `http_kernel` service
//! (or its `http_cache` one), resets services between main requests and
//! applies the trusted hosts and proxies of its parameters.
//!
//! An application kernel (`class Kernel extends BaseKernel`) is a type
//! that implements [`KernelSubclass`], whose methods default to
//! upstream's; [`Kernel`] puts it under `AbstractKernel`, and the
//! application kernel is an [`AppKernel`], shared (`Arc`). Its methods
//! beyond `AbstractKernel`'s are [`KernelMethods`]'.
//!
//! Like `KernelTrait` here, the container is built and compiled in
//! memory on the first boot of a kernel, and on each one with debug;
//! nothing is dumped, so there is no preload file to append to. The
//! warmers run when the kernel builds its container. A service the kernel calls as an
//! HTTP kernel (`http_kernel`, `http_cache`) is an [`HttpKernelObject`];
//! `services_resetter` and `cache_warmer` are called through their PHP
//! methods.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Kernel.php KernelInterface.php RebootableInterface.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface as BaseBundleInterface,
    KernelInterface as BaseKernelInterface, KernelSubclass as BaseKernelSubclass,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFileLoader, SharedContainer};
use symfony_dependency_injection::services_resetter::ServicesResetter;
use symfony_event_dispatcher::dependency_injection::register_listener_resolver;
use symfony_event_dispatcher::{Callable, EventDispatcherInterface, EventObject, UndefinedMethod};
use symfony_http_foundation::php::with_globals;
use symfony_http_foundation::request::{Request, RequestSettings};
use symfony_http_foundation::request_stack::RequestHandle;

use crate::bundle::bundle_interface::namespace_of;
use crate::bundle::{BUNDLE_INTERFACE, BundleAdapter, BundleInterface};
use crate::controller::ResponseHandle;
use crate::exception::Throwable;
use crate::http_kernel::{HttpKernelInterface, TerminableInterface};

/// `Kernel::VERSION`.
pub const VERSION: &str = "8.2.3";
/// `Kernel::VERSION_ID`.
pub const VERSION_ID: i64 = 80203;
/// `Kernel::MAJOR_VERSION`.
pub const MAJOR_VERSION: i64 = 8;
/// `Kernel::MINOR_VERSION`.
pub const MINOR_VERSION: i64 = 2;
/// `Kernel::RELEASE_VERSION`.
pub const RELEASE_VERSION: i64 = 2;
/// `Kernel::EXTRA_VERSION`.
pub const EXTRA_VERSION: &str = "";
/// `Kernel::END_OF_MAINTENANCE`.
pub const END_OF_MAINTENANCE: &str = "07/2027";
/// `Kernel::END_OF_LIFE`.
pub const END_OF_LIFE: &str = "07/2027";

/// `Symfony\Component\HttpKernel\Kernel`.
pub const KERNEL_CLASS: &str = "Symfony\\Component\\HttpKernel\\Kernel";

/// The classes and interfaces a `Kernel` is an instance of, beyond
/// `AbstractKernel`'s.
const KERNEL_PARENTS: [&str; 5] = [
    KERNEL_CLASS,
    "Symfony\\Component\\HttpKernel\\KernelInterface",
    "Symfony\\Component\\HttpKernel\\HttpKernelInterface",
    "Symfony\\Component\\HttpKernel\\RebootableInterface",
    "Symfony\\Component\\HttpKernel\\TerminableInterface",
];

/// An application kernel: `AbstractKernel` over [`Kernel`].
pub type AppKernel<K> = AbstractKernel<Kernel<K>>;

/// A PHP exception of the global namespace (`\LogicException`, `\Error`,
/// ...).
fn global(class: &str, message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Other(class.to_owned()), message.into())
}

/// A container error as the `\Throwable` `handle()` and `terminate()`
/// give.
fn throwable(error: Error) -> Throwable {
    Arc::new(error)
}

/// A service the kernel calls as an HTTP kernel: an object of `class`
/// that implements `HttpKernelInterface`, and `TerminableInterface` when
/// it has a `terminable` side.
#[derive(Clone)]
pub struct HttpKernelObject {
    class: String,
    kernel: Arc<dyn HttpKernelInterface>,
    terminable: Option<Arc<dyn TerminableInterface + Send + Sync>>,
}

impl fmt::Debug for HttpKernelObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpKernelObject")
            .field("class", &self.class)
            .field("terminable", &self.terminable.is_some())
            .finish_non_exhaustive()
    }
}

impl HttpKernelObject {
    /// An object of `class` that is an `HttpKernelInterface` only.
    pub fn new(class: impl Into<String>, kernel: Arc<dyn HttpKernelInterface>) -> Self {
        Self {
            class: class.into(),
            kernel,
            terminable: None,
        }
    }

    /// An object of `class` that is both an `HttpKernelInterface` and a
    /// `TerminableInterface`.
    pub fn terminable<T>(class: impl Into<String>, kernel: Arc<T>) -> Self
    where
        T: HttpKernelInterface + TerminableInterface + Send + Sync + 'static,
    {
        Self {
            class: class.into(),
            kernel: kernel.clone(),
            terminable: Some(kernel),
        }
    }

    /// A kernel as an object of `class`: `TerminableInterface` when the
    /// kernel is one.
    pub fn from_kernel(class: impl Into<String>, kernel: Arc<dyn KernelInterface>) -> Self {
        let terminable: Option<Arc<dyn TerminableInterface + Send + Sync>> = kernel
            .as_terminable()
            .is_some()
            .then(|| Arc::new(KernelTerminable(kernel.clone())) as _);
        Self {
            class: class.into(),
            kernel,
            terminable,
        }
    }

    /// The object as a PHP value (a service).
    pub fn into_value(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// The HTTP kernel a PHP value holds, if it is one.
    pub fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Object(object) => object.downcast_ref::<Self>().cloned(),
            _ => None,
        }
    }

    /// The object's `HttpKernelInterface` side.
    pub fn http_kernel(&self) -> &Arc<dyn HttpKernelInterface> {
        &self.kernel
    }

    /// The object's `TerminableInterface` side, if it is one.
    pub fn as_terminable(&self) -> Option<&Arc<dyn TerminableInterface + Send + Sync>> {
        self.terminable.as_ref()
    }
}

/// A kernel's `TerminableInterface` side, shared with the kernel.
struct KernelTerminable(Arc<dyn KernelInterface>);

impl TerminableInterface for KernelTerminable {
    fn terminate(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> std::result::Result<(), Throwable> {
        match self.0.as_terminable() {
            Some(kernel) => kernel.terminate(request, response),
            None => Ok(()),
        }
    }
}

impl PhpObject for HttpKernelObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case("Symfony\\Component\\HttpKernel\\HttpKernelInterface")
            || (self.terminable.is_some()
                && class
                    .eq_ignore_ascii_case("Symfony\\Component\\HttpKernel\\TerminableInterface"))
    }
}

/// `$object->$method(...$arguments)` on a service.
fn call_method(service: &Value, method: &str, arguments: &[Value]) -> Result<Value> {
    let Value::Object(object) = service else {
        return Err(global(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                service.debug_type()
            ),
        ));
    };
    match object.call_method(method, arguments) {
        Some(Ok(value)) => Ok(value),
        Some(Err(thrown)) => Err(global(
            &thrown.class,
            thrown.message.to_string_lossy().into_owned(),
        )),
        None => Err(global(
            "Error",
            format!("Call to undefined method {}::{method}()", object.class()),
        )),
    }
}

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `trim()`'s and PCRE `\s`'s whitespace.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

/// `preg_split('/\s*+,\s*+(?![^{]*})/', $hosts)`: the commas outside
/// `{...}` quantifiers split, with the whitespace around them.
fn split_trusted_hosts(hosts: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut rest = hosts;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if c == ',' {
            let after = rest.trim_start_matches(is_space);
            // (?![^{]*}): the next brace after the comma is not a `}`.
            let in_braces = after.find(['{', '}']).is_some_and(|i| &after[i..=i] == "}");
            if !in_braces {
                let trimmed = current.trim_end_matches(is_space).len();
                current.truncate(trimmed);
                parts.push(std::mem::take(&mut current));
                rest = after;
                continue;
            }
        }
        current.push(c);
    }
    parts.push(current);
    parts
}

/// `Request::HEADER_*` by name.
fn header_constant(name: &str) -> Option<i64> {
    Some(match name {
        "FORWARDED" => Request::HEADER_FORWARDED,
        "X_FORWARDED_FOR" => Request::HEADER_X_FORWARDED_FOR,
        "X_FORWARDED_HOST" => Request::HEADER_X_FORWARDED_HOST,
        "X_FORWARDED_PROTO" => Request::HEADER_X_FORWARDED_PROTO,
        "X_FORWARDED_PORT" => Request::HEADER_X_FORWARDED_PORT,
        "X_FORWARDED_PREFIX" => Request::HEADER_X_FORWARDED_PREFIX,
        "X_FORWARDED_AWS_ELB" => Request::HEADER_X_FORWARDED_AWS_ELB,
        "X_FORWARDED_TRAEFIK" => Request::HEADER_X_FORWARDED_TRAEFIK,
        _ => return None,
    })
}

/// The values of a PHP list, as strings.
fn strings_of(array: &PhpArray) -> Vec<String> {
    array.iter().map(|(_, value)| string_of(value)).collect()
}

/// `array_map('trim', explode(',', $value))`.
fn explode_trim(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|part| part.trim_matches(is_space).to_owned())
        .collect()
}

/// A foundation error as a kernel error.
fn from_foundation(error: &symfony_http_foundation::exception::Error) -> Error {
    global("RuntimeException", error.to_string())
}

/// What a `Kernel` changes as it handles requests.
#[derive(Debug, Default)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
struct State {
    /// `$warmupDir`.
    warmup_dir: Option<String>,
    /// `$requestStackSize`.
    request_stack_size: i64,
    /// `$resetServices`.
    reset_services: bool,
    /// `$handlingHttpCache`.
    handling_http_cache: bool,
    /// `$remoteAddrTrustedProxy`.
    remote_addr_trusted_proxy: Option<PhpString>,
    /// The static properties of `Request` after the boot, and
    /// `$remoteAddrTrustedProxy` at that time. In PHP they live as long as
    /// the kernel; here each PHP request of a server starts without them.
    request_settings: Option<(RequestSettings, Option<PhpString>)>,
}

impl State {
    /// Gives `Request` the settings of the boot, in a new PHP request.
    fn restore_request_settings(&mut self) {
        if let Some((settings, remote_addr)) = &self.request_settings
            && settings.restore()
        {
            self.remote_addr_trusted_proxy.clone_from(remote_addr);
        }
    }
}

/// `abstract class Kernel extends AbstractKernel`, over the application
/// kernel `K`.
pub struct Kernel<K> {
    subclass: K,
    state: Mutex<State>,
}

impl<K: KernelSubclass> fmt::Debug for Kernel<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(self.subclass.class())
            .finish_non_exhaustive()
    }
}

/// `clone $kernel`: `__clone()` resets the request stack size and the
/// service reset and HTTP cache flags.
impl<K: Clone> Clone for Kernel<K> {
    fn clone(&self) -> Self {
        let warmup_dir = self.state().warmup_dir.clone();
        Self {
            subclass: self.subclass.clone(),
            state: Mutex::new(State {
                warmup_dir,
                ..State::default()
            }),
        }
    }
}

impl<K> Kernel<K> {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The application kernel.
    pub fn subclass(&self) -> &K {
        &self.subclass
    }
}

impl<K: KernelSubclass> Kernel<K> {
    /// `new static($environment, $debug)`, with the process's globals.
    pub fn create(environment: &str, debug: bool, subclass: K) -> Result<Arc<AppKernel<K>>> {
        AbstractKernel::new(environment, debug, Self::wrap(subclass))
    }

    /// The `AbstractKernel` subclass for the application kernel
    /// `subclass` (for `AbstractKernel::with_globals()`).
    pub fn wrap(subclass: K) -> Self {
        register_listener_resolver(kernel_listener::<K>);
        register_kernel_resolver(kernel_interface::<K>);
        Self {
            subclass,
            state: Mutex::new(State::default()),
        }
    }
}

/// The `kernel` service as the object of its container's listeners
/// (`[$kernel, 'onKernelException']`): calls go to
/// [`KernelSubclass::call_listener`]. It holds the kernel weakly: the
/// kernel's container holds the listener.
struct KernelListener<K: KernelSubclass> {
    class: &'static str,
    kernel: std::sync::Weak<AppKernel<K>>,
}

impl<K: KernelSubclass> Callable for KernelListener<K> {
    fn class(&self) -> &'static str {
        self.class
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), symfony_event_dispatcher::Throwable> {
        let Some(kernel) = self.kernel.upgrade() else {
            return Err(UndefinedMethod::error(self.class, method));
        };
        match kernel
            .subclass()
            .subclass()
            .call_listener(&kernel, method, event, event_name)
        {
            Some(result) => result.map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable),
            None => Err(UndefinedMethod::error(self.class, method)),
        }
    }
}

/// Gives the kernel of a `kernel` service value, for one kernel type.
type KernelResolver = fn(&Value) -> Option<Arc<dyn KernelInterface>>;

static KERNEL_RESOLVERS: Mutex<Vec<KernelResolver>> = Mutex::new(Vec::new());

fn register_kernel_resolver(resolver: KernelResolver) {
    let mut resolvers = KERNEL_RESOLVERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if !resolvers.iter().any(|r| std::ptr::fn_addr_eq(*r, resolver)) {
        resolvers.push(resolver);
    }
}

/// The kernel of a `kernel` service of type `AppKernel<K>`.
fn kernel_interface<K: KernelSubclass>(service: &Value) -> Option<Arc<dyn KernelInterface>> {
    let kernel = service.as_object()?.downcast_ref::<AppKernel<K>>()?;
    let kernel: Arc<dyn KernelInterface> = kernel.arc().ok()?;
    Some(kernel)
}

/// The kernel that a `kernel` service value is (`$container->get('kernel')`
/// handed to a service's constructor), for an application kernel made
/// by [`Kernel::create`] or [`Kernel::wrap`].
pub fn kernel_of(service: &Value) -> Option<Arc<dyn KernelInterface>> {
    let resolvers = KERNEL_RESOLVERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    resolvers.iter().find_map(|resolve| resolve(service))
}

/// The listener object of a `kernel` service of type `AppKernel<K>`.
fn kernel_listener<K: KernelSubclass>(service: &Value) -> Option<symfony_event_dispatcher::Object> {
    let kernel = service.as_object()?.downcast_ref::<AppKernel<K>>()?;
    let kernel = kernel.arc().ok()?;
    let class = intern(kernel.subclass().subclass().class());
    Some(Arc::new(KernelListener {
        class,
        kernel: Arc::downgrade(&kernel),
    }))
}

/// `name` as a `&'static str`, allocated once per distinct name.
fn intern(name: &str) -> &'static str {
    static NAMES: Mutex<std::collections::BTreeSet<&'static str>> =
        Mutex::new(std::collections::BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(interned) = names.get(name) {
        return interned;
    }
    let interned: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.insert(interned);
    interned
}

/// The methods an application kernel may override; each defaults to
/// `Kernel`'s (or `AbstractKernel`'s, or `KernelTrait`'s), which the
/// override can still call on the kernel ([`KernelMethods`]'
/// `parent_*()`, `AbstractKernel`'s `parent_*()` and `do_*()`).
pub trait KernelSubclass: Send + Sync + Sized + 'static {
    /// `static::class`.
    fn class(&self) -> &str;

    /// `(new \ReflectionObject($this))->getFileName()`.
    fn file_name(&self) -> Option<String> {
        None
    }

    /// `$this instanceof $class` for a parent class or an interface of
    /// the application kernel beyond `Kernel`'s.
    fn instance_of(&self, _class: &str) -> bool {
        false
    }

    /// The application kernel's own public methods, beyond the kernel's,
    /// for run-time code handed the `kernel` service.
    fn methods(&self) -> Vec<String> {
        Vec::new()
    }

    /// `$kernel->$name(...$arguments)` for one of [`Self::methods`];
    /// `None` for another name.
    fn call_method(
        &self,
        _kernel: &AppKernel<Self>,
        _name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        None
    }

    /// `$kernel->$method($event, $eventName, $dispatcher)` for a kernel
    /// that is one of its container's event listeners (a kernel that
    /// implements `EventSubscriberInterface`); `None` for a method it
    /// does not have.
    fn call_listener(
        &self,
        _kernel: &AppKernel<Self>,
        _method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
    ) -> Option<std::result::Result<(), Throwable>> {
        None
    }

    /// `boot()`.
    fn boot(&self, kernel: &AppKernel<Self>) -> Result<()> {
        kernel.parent_kernel_boot()
    }

    /// `shutdown()`.
    fn shutdown(&self, kernel: &AppKernel<Self>) -> Result<()> {
        kernel.parent_kernel_shutdown()
    }

    /// `getBundles()`.
    fn get_bundles(&self, kernel: &AppKernel<Self>) -> Vec<(String, Arc<dyn BaseBundleInterface>)> {
        kernel.bundles()
    }

    /// `getBundle($name)`.
    fn get_bundle(
        &self,
        kernel: &AppKernel<Self>,
        name: &str,
    ) -> Result<Arc<dyn BaseBundleInterface>> {
        kernel.bundle(name)
    }

    /// `getProjectDir()`.
    fn get_project_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        kernel.parent_get_project_dir()
    }

    /// `getCacheDir()`.
    fn get_cache_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        kernel.parent_get_cache_dir()
    }

    /// `getBuildDir()`.
    fn get_build_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        kernel.subclass().subclass().get_cache_dir(kernel)
    }

    /// `getConfigDir()`.
    fn get_config_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        kernel.do_get_config_dir()
    }

    /// `getShareDir()`.
    fn get_share_dir(&self, kernel: &AppKernel<Self>) -> Result<Option<String>> {
        kernel.subclass().subclass().get_cache_dir(kernel).map(Some)
    }

    /// `getLogDir()`.
    fn get_log_dir(&self, kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/var/log", kernel.project_dir()?)))
    }

    /// `getCharset()`.
    fn get_charset(&self, _kernel: &AppKernel<Self>) -> String {
        "UTF-8".to_owned()
    }

    /// `initializeBundles()`.
    fn initialize_bundles(&self, kernel: &AppKernel<Self>) -> Result<()> {
        kernel.parent_initialize_bundles()
    }

    /// `initializeContainer()`.
    fn initialize_container(&self, kernel: &AppKernel<Self>) -> Result<()> {
        kernel.parent_initialize_container()
    }

    /// `build($container)`.
    fn build(&self, _kernel: &AppKernel<Self>, _container: &mut ContainerBuilder) -> Result<()> {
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
        kernel: &AppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        kernel.do_configure_container(container)
    }

    /// `getBundlesDefinition()`.
    fn get_bundles_definition(&self, kernel: &AppKernel<Self>) -> Result<Vec<(String, PhpArray)>> {
        kernel.do_get_bundles_definition()
    }

    /// `registerBundles()`.
    fn register_bundles(
        &self,
        kernel: &AppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BaseBundleInterface>>> {
        kernel.do_register_bundles()
    }

    /// `registerContainerConfiguration($loader)`.
    fn register_container_configuration(
        &self,
        kernel: &AppKernel<Self>,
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
    fn get_kernel_parameters(&self, kernel: &AppKernel<Self>) -> Result<PhpArray> {
        kernel.parent_get_kernel_parameters()
    }

    /// `getContainerClass()`.
    fn get_container_class(&self, kernel: &AppKernel<Self>) -> Result<String> {
        kernel.do_get_container_class()
    }

    /// `$this` as the container's extension, for a kernel that implements
    /// `ExtensionInterface`.
    fn extension(
        &self,
        _kernel: &AppKernel<Self>,
    ) -> Option<Arc<dyn symfony_dependency_injection::extension::ExtensionInterface>> {
        None
    }

    /// `$this` as a compiler pass, for a kernel that implements
    /// `CompilerPassInterface`.
    fn compiler_pass(
        &self,
        _kernel: &AppKernel<Self>,
    ) -> Option<symfony_dependency_injection::compiler::Pass> {
        None
    }

    /// `getHttpKernel()`.
    fn get_http_kernel(&self, kernel: &AppKernel<Self>) -> Result<HttpKernelObject> {
        kernel.parent_get_http_kernel()
    }

    /// `warmUp($cacheDir, $buildDir)` for a kernel that implements
    /// `WarmableInterface`: the files to preload; `None` for one that
    /// does not.
    fn warm_up(
        &self,
        _kernel: &AppKernel<Self>,
        _cache_dir: &str,
        _build_dir: Option<&str>,
    ) -> Option<Result<Vec<String>>> {
        None
    }

    /// The bundle classes `config/bundles.php` and `#[RequiredBundle]`
    /// name.
    fn bundle_classes(&self) -> &BundleClasses {
        static NONE: std::sync::OnceLock<BundleClasses> = std::sync::OnceLock::new();
        NONE.get_or_init(BundleClasses::new)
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

impl<K: KernelSubclass> BaseKernelSubclass for Kernel<K> {
    fn class(&self) -> &str {
        self.subclass.class()
    }

    fn file_name(&self) -> Option<String> {
        self.subclass.file_name()
    }

    fn instance_of(&self, class: &str) -> bool {
        let trimmed = class.trim_start_matches('\\');
        KERNEL_PARENTS
            .iter()
            .any(|c| c.eq_ignore_ascii_case(trimmed))
            || self.subclass.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.subclass.methods()
    }

    fn call_method(
        &self,
        kernel: &AppKernel<K>,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        self.subclass.call_method(kernel, name, arguments)
    }

    fn boot(&self, kernel: &AppKernel<K>) -> Result<()> {
        self.subclass.boot(kernel)
    }

    fn shutdown(&self, kernel: &AppKernel<K>) -> Result<()> {
        self.subclass.shutdown(kernel)
    }

    fn get_bundles(&self, kernel: &AppKernel<K>) -> Vec<(String, Arc<dyn BaseBundleInterface>)> {
        self.subclass.get_bundles(kernel)
    }

    fn get_bundle(
        &self,
        kernel: &AppKernel<K>,
        name: &str,
    ) -> Result<Arc<dyn BaseBundleInterface>> {
        self.subclass.get_bundle(kernel, name)
    }

    fn instantiate_bundle(
        &self,
        _kernel: &AppKernel<K>,
        class: &str,
    ) -> Result<Arc<dyn BaseBundleInterface>> {
        Ok(adapted(
            BaseKernelSubclass::bundle_classes(self).instantiate(class)?,
        ))
    }

    fn get_project_dir(&self, kernel: &AppKernel<K>) -> Result<String> {
        self.subclass.get_project_dir(kernel)
    }

    fn get_cache_dir(&self, kernel: &AppKernel<K>) -> Result<String> {
        self.subclass.get_cache_dir(kernel)
    }

    fn get_build_dir(&self, kernel: &AppKernel<K>) -> Result<String> {
        self.subclass.get_build_dir(kernel)
    }

    fn get_config_dir(&self, kernel: &AppKernel<K>) -> Result<String> {
        self.subclass.get_config_dir(kernel)
    }

    fn get_share_dir(&self, kernel: &AppKernel<K>) -> Result<Option<String>> {
        self.subclass.get_share_dir(kernel)
    }

    fn get_log_dir(&self, kernel: &AppKernel<K>) -> Result<Option<String>> {
        self.subclass.get_log_dir(kernel)
    }

    fn initialize_bundles(&self, kernel: &AppKernel<K>) -> Result<()> {
        self.subclass.initialize_bundles(kernel)
    }

    fn initialize_container(&self, kernel: &AppKernel<K>) -> Result<()> {
        self.subclass.initialize_container(kernel)
    }

    fn build(&self, kernel: &AppKernel<K>, container: &mut ContainerBuilder) -> Result<()> {
        self.subclass.build(kernel, container)
    }

    fn configure_container_type(&self) -> Option<&'static str> {
        self.subclass.configure_container_type()
    }

    fn configure_container(
        &self,
        kernel: &AppKernel<K>,
        container: &ContainerConfigurator,
        loader: &Arc<dyn LoaderInterface>,
        builder: &SharedContainer,
    ) -> Result<()> {
        self.subclass
            .configure_container(kernel, container, loader, builder)
    }

    fn get_bundles_definition(&self, kernel: &AppKernel<K>) -> Result<Vec<(String, PhpArray)>> {
        self.subclass.get_bundles_definition(kernel)
    }

    fn register_bundles(&self, kernel: &AppKernel<K>) -> Result<Vec<Arc<dyn BaseBundleInterface>>> {
        self.subclass.register_bundles(kernel)
    }

    /// `getEffectiveBuildDir()`: the warm-up directory while rebooting
    /// into one.
    fn get_effective_build_dir(&self, kernel: &AppKernel<K>) -> Result<String> {
        let warmup_dir = self.state().warmup_dir.clone();
        match warmup_dir.filter(|dir| !dir.is_empty() && dir != "0") {
            Some(dir) => Ok(dir),
            None => self.subclass.get_build_dir(kernel),
        }
    }

    fn register_container_configuration(
        &self,
        kernel: &AppKernel<K>,
        container: &SharedContainer,
        loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        self.subclass
            .register_container_configuration(kernel, container, loader)
    }

    fn get_allowed_envs(&self) -> Vec<String> {
        self.subclass.get_allowed_envs()
    }

    fn get_kernel_parameters(&self, kernel: &AppKernel<K>) -> Result<PhpArray> {
        self.subclass.get_kernel_parameters(kernel)
    }

    fn get_container_class(&self, kernel: &AppKernel<K>) -> Result<String> {
        self.subclass.get_container_class(kernel)
    }

    fn extension(
        &self,
        kernel: &AppKernel<K>,
    ) -> Option<Arc<dyn symfony_dependency_injection::extension::ExtensionInterface>> {
        self.subclass.extension(kernel)
    }

    fn compiler_pass(
        &self,
        kernel: &AppKernel<K>,
    ) -> Option<symfony_dependency_injection::compiler::Pass> {
        self.subclass.compiler_pass(kernel)
    }

    fn bundle_classes(&self) -> &BundleClasses {
        self.subclass.bundle_classes()
    }

    fn bundles_file(&self, path: &str) -> Option<PhpArray> {
        self.subclass.bundles_file(path)
    }

    fn register_php_files(&self, loader: &PhpFileLoader) {
        self.subclass.register_php_files(loader);
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        self.subclass.class_registry()
    }
}

/// `$bundle->getNamespace()` for a bundle the kernel holds.
pub fn bundle_namespace(bundle: &Arc<dyn BaseBundleInterface>) -> String {
    match bundle
        .as_any()
        .and_then(|any| any.downcast_ref::<BundleAdapter>())
    {
        Some(adapter) => adapter.get_namespace(),
        None => namespace_of(bundle.class()),
    }
}

/// `$parameters[$outer][$name] = $value`, creating the inner array.
fn set_nested(parameters: &mut PhpArray, outer: &str, name: &str, value: Value) {
    let key = Key::from(outer);
    let mut inner = match parameters.get(&key) {
        Some(Value::Array(array)) => array.clone(),
        _ => PhpArray::new(),
    };
    inner.insert(Key::from(name), value);
    parameters.insert(key, Value::Array(inner));
}

/// `$bundle instanceof BundleInterface ? $bundle : new
/// BundleAdapter($bundle)`.
fn adapted(bundle: Arc<dyn BaseBundleInterface>) -> Arc<dyn BaseBundleInterface> {
    if bundle.instance_of(BUNDLE_INTERFACE) {
        bundle
    } else {
        Arc::new(BundleAdapter::new(bundle))
    }
}

/// `Kernel`'s methods beyond `AbstractKernel`'s: the request handling,
/// and the upstream implementations an application kernel's overrides
/// call (`parent_*()`).
pub trait KernelMethods {
    /// `Kernel::boot()`.
    fn parent_kernel_boot(&self) -> Result<()>;

    /// `Kernel::shutdown()`.
    fn parent_kernel_shutdown(&self) -> Result<()>;

    /// `Kernel::getCacheDir()`.
    fn parent_get_cache_dir(&self) -> Result<String>;

    /// `Kernel::initializeBundles()`: bundles that are not `HttpKernel`
    /// bundles are wrapped in a `BundleAdapter`.
    fn parent_initialize_bundles(&self) -> Result<()>;

    /// `Kernel::initializeContainer()`: initializes the container, then
    /// runs the warmers.
    fn parent_initialize_container(&self) -> Result<()>;

    /// `Kernel::getKernelParameters()`.
    fn parent_get_kernel_parameters(&self) -> Result<PhpArray>;

    /// `Kernel::getHttpKernel()`: the container's `http_kernel`.
    fn parent_get_http_kernel(&self) -> Result<HttpKernelObject>;

    /// `getCharset()`.
    fn get_charset(&self) -> String;

    /// `reboot($warmupDir)`.
    fn reboot(&self, warmup_dir: Option<&str>) -> Result<()>;

    /// `handle($request, $type, $catch)`.
    fn handle_request(
        &self,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable>;

    /// `terminate($request, $response)`.
    fn terminate_request(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable>;
}

/// The part of `handle()` that trusts the `REMOTE_ADDR` of each main
/// request, when `kernel.trusted_proxies` has `REMOTE_ADDR`.
trait ResolveRemoteAddr {
    fn resolve_remote_addr(&self, request: &RequestHandle) -> Result<(), Throwable>;
}

impl<K: KernelSubclass> ResolveRemoteAddr for AppKernel<K> {
    fn resolve_remote_addr(&self, request: &RequestHandle) -> Result<(), Throwable> {
        let mut state = self.subclass().state();
        if state.request_stack_size != 0 || state.handling_http_cache {
            return Ok(());
        }
        let Some(known) = &state.remote_addr_trusted_proxy else {
            return Ok(());
        };

        let mut trusted_proxies = Request::get_trusted_proxies();
        let Some(proxy) = trusted_proxies.iter_mut().find(|proxy| *proxy == known) else {
            return Ok(());
        };
        let remote_addr = request.with(|r| r.server().get("REMOTE_ADDR", Value::Null));
        *proxy = PhpString::from(string_of(&remote_addr));
        state.remote_addr_trusted_proxy = Some(proxy.clone());
        drop(state);
        Request::set_trusted_proxies(trusted_proxies, Request::get_trusted_header_set())
            .map_err(|e| throwable(from_foundation(&e)))
    }
}

impl<K: KernelSubclass> KernelMethods for AppKernel<K> {
    fn parent_kernel_boot(&self) -> Result<()> {
        if self.is_booted() {
            let reset = {
                let state = self.subclass().state();
                state.request_stack_size == 0 && state.reset_services
            };
            if reset {
                if let Some(container) = self.container_if_set()
                    && container.has("services_resetter")
                {
                    let resetter = container
                        .get("services_resetter", InvalidBehavior::Exception)?
                        .unwrap_or_default();
                    reset_services(&resetter)?;
                }
                self.subclass().state().reset_services = false;
                if self.debug() {
                    self.reset_start_time();
                }
            }

            return Ok(());
        }

        if self.container_if_set().is_none() {
            self.pre_boot()?;
        }

        let container = self.container_if_set();
        for (_, bundle) in self.loaded_bundles() {
            bundle.set_container(container.clone());
            bundle.boot()?;
        }

        self.set_booted(true);
        let mut state = self.subclass().state();
        let remote_addr = state.remote_addr_trusted_proxy.clone();
        state.request_settings = Some((RequestSettings::of_kernel(), remote_addr));
        Ok(())
    }

    fn parent_kernel_shutdown(&self) -> Result<()> {
        self.parent_shutdown()?;
        let mut state = self.subclass().state();
        state.request_stack_size = 0;
        state.reset_services = false;
        state.request_settings = None;
        Ok(())
    }

    fn parent_get_cache_dir(&self) -> Result<String> {
        Ok(format!(
            "{}/var/cache/{}",
            self.project_dir()?,
            self.environment()
        ))
    }

    fn parent_initialize_bundles(&self) -> Result<()> {
        self.do_initialize_bundles()?;

        let bundles = self
            .bundles()
            .into_iter()
            .map(|(name, bundle)| (name, adapted(bundle)))
            .collect();
        self.replace_bundles(bundles);
        Ok(())
    }

    fn parent_initialize_container(&self) -> Result<()> {
        let cache_path = format!(
            "{}/{}.php",
            self.get_effective_build_dir()?,
            self.get_container_class()?
        );
        let mtime = || {
            std::fs::metadata(&cache_path)
                .and_then(|m| m.modified())
                .ok()
        };
        let old_mtime = mtime();
        let is_built = self.has_built_container()?;

        self.do_initialize_container()?;

        if is_built || (old_mtime.is_some() && mtime() == old_mtime) {
            return Ok(());
        }

        let container = self.container()?;
        let build_dir = string_of(&container.get_parameter("kernel.build_dir")?);
        let cache_dir = string_of(&container.get_parameter("kernel.cache_dir")?);
        let mut preload =
            match self
                .subclass()
                .subclass()
                .warm_up(self, &cache_dir, Some(&build_dir))
            {
                Some(preload) => preload?,
                None => Vec::new(),
            };

        if container.has("cache_warmer") {
            let cache_warmer = container
                .get("cache_warmer", InvalidBehavior::Exception)?
                .unwrap_or_default();

            if cache_dir != build_dir {
                call_method(&cache_warmer, "enableOptionalWarmers", &[])?;
            }

            let warmed = call_method(
                &cache_warmer,
                "warmUp",
                &[
                    Value::from(cache_dir.as_str()),
                    Value::from(build_dir.as_str()),
                ],
            )?;
            if let Value::Array(files) = warmed {
                preload.extend(strings_of(&files));
            }
        }

        let preload_file = format!("{build_dir}/{}.preload.php", self.get_container_class()?);
        if !preload.is_empty() && symfony_finder::fs::file_exists(preload_file.as_bytes()) {
            return Err(global(
                "LogicException",
                format!(
                    "Appending to the preload file \"{preload_file}\" is not supported: the container is not dumped to PHP."
                ),
            ));
        }
        Ok(())
    }

    fn parent_get_kernel_parameters(&self) -> Result<PhpArray> {
        let mut parameters = self.do_get_kernel_parameters()?;
        let charset = Key::from("kernel.charset");
        if parameters.get(&charset).is_none() {
            parameters.insert(charset, Value::from(KernelMethods::get_charset(self)));
        }

        for (name, bundle) in self.bundles() {
            if let Some(adapter) = bundle
                .as_any()
                .and_then(|any| any.downcast_ref::<BundleAdapter>())
            {
                set_nested(
                    &mut parameters,
                    "kernel.bundles",
                    &name,
                    Value::from(adapter.get_inner_bundle().class()),
                );
            }
            let key = Key::from("kernel.bundles_metadata");
            let mut metadata = match parameters.get(&key) {
                Some(Value::Array(array)) => array.clone(),
                _ => PhpArray::new(),
            };
            let bundle_key = Key::from(name.as_str());
            let mut entry = match metadata.get(&bundle_key) {
                Some(Value::Array(array)) => array.clone(),
                _ => PhpArray::new(),
            };
            entry.insert(
                Key::from("namespace"),
                Value::from(bundle_namespace(&bundle)),
            );
            metadata.insert(bundle_key, Value::Array(entry));
            parameters.insert(key, Value::Array(metadata));
        }

        Ok(parameters)
    }

    fn parent_get_http_kernel(&self) -> Result<HttpKernelObject> {
        let service = self
            .container()?
            .get("http_kernel", InvalidBehavior::Exception)?
            .unwrap_or_default();
        HttpKernelObject::from_value(&service).ok_or_else(|| {
            global(
                "TypeError",
                format!(
                    "{KERNEL_CLASS}::getHttpKernel(): Return value must be of type Symfony\\Component\\HttpKernel\\HttpKernelInterface, {} returned",
                    service.debug_type()
                ),
            )
        })
    }

    fn get_charset(&self) -> String {
        self.subclass().subclass().get_charset(self)
    }

    fn reboot(&self, warmup_dir: Option<&str>) -> Result<()> {
        BaseKernelInterface::shutdown(self)?;
        self.subclass().state().warmup_dir = warmup_dir.map(str::to_owned);
        BaseKernelInterface::boot(self)
    }

    fn handle_request(
        &self,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        if self.container_if_set().is_none() {
            self.pre_boot().map_err(throwable)?;
        }
        self.subclass().state().restore_request_settings();

        // Resolve REMOTE_ADDR again for each main request, except for the ones forwarded by HttpCache, which come from 127.0.0.1
        if request_type == <dyn HttpKernelInterface>::MAIN_REQUEST
            && !request.with(|r| r.server().has(Request::SUB_REQUEST_TRUSTED_HEADER_SET))
        {
            self.resolve_remote_addr(request)?;
        }

        let container = self.container().map_err(throwable)?;
        let use_http_cache = request_type == <dyn HttpKernelInterface>::MAIN_REQUEST
            && !self.subclass().state().handling_http_cache
            && container.has("http_cache");
        if use_http_cache {
            self.subclass().state().handling_http_cache = true;

            let result = container
                .get("http_cache", InvalidBehavior::Exception)
                .map_err(throwable)
                .and_then(|service| {
                    let service = service.unwrap_or_default();
                    match HttpKernelObject::from_value(&service) {
                        Some(cache) => cache.kernel.handle(request, request_type, catch),
                        None => Err(throwable(undefined_method(&service, "handle"))),
                    }
                });

            let mut state = self.subclass().state();
            state.handling_http_cache = false;
            state.reset_services = true;
            return result;
        }

        BaseKernelInterface::boot(self).map_err(throwable)?;
        {
            let mut state = self.subclass().state();
            state.request_stack_size += 1;
            if !state.handling_http_cache {
                state.reset_services = true;
            }
        }

        let result = self
            .subclass()
            .subclass()
            .get_http_kernel(self)
            .map_err(throwable)
            .and_then(|kernel| kernel.kernel.handle(request, request_type, catch));
        self.subclass().state().request_stack_size -= 1;
        result
    }

    fn terminate_request(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        if !self.is_booted() {
            return Ok(());
        }

        let container = self.container().map_err(throwable)?;
        if !self.subclass().state().handling_http_cache && container.has("http_cache") {
            let service = container
                .get("http_cache", InvalidBehavior::Exception)
                .map_err(throwable)?
                .unwrap_or_default();
            if let Some(http_cache) = HttpKernelObject::from_value(&service)
                && let Some(terminable) = http_cache.terminable
            {
                self.subclass().state().handling_http_cache = true;
                let result = terminable.terminate(request, response);
                self.subclass().state().handling_http_cache = false;
                return result;
            }
        }

        let subclass = self.subclass().subclass();
        if subclass
            .get_http_kernel(self)
            .map_err(throwable)?
            .terminable
            .is_some()
            && let Some(terminable) = subclass
                .get_http_kernel(self)
                .map_err(throwable)?
                .terminable
        {
            terminable.terminate(request, response)?;
        }
        Ok(())
    }
}

/// PHP's `Error` for a call to a missing method.
fn undefined_method(service: &Value, method: &str) -> Error {
    match service {
        Value::Object(object) => global(
            "Error",
            format!("Call to undefined method {}::{method}()", object.class()),
        ),
        _ => global(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                service.debug_type()
            ),
        ),
    }
}

/// `$this->container->get('services_resetter')->reset()`.
fn reset_services(resetter: &Value) -> Result<()> {
    if let Value::Object(object) = resetter
        && let Some(resetter) = object.downcast_ref::<ServicesResetter>()
    {
        return resetter.reset();
    }
    call_method(resetter, "reset", &[]).map(drop)
}

/// The private `preBoot()`.
trait PreBoot {
    fn pre_boot(&self) -> Result<()>;
}

impl<K: KernelSubclass> PreBoot for AppKernel<K> {
    fn pre_boot(&self) -> Result<()> {
        self.subclass().state().remote_addr_trusted_proxy = None;

        if self.debug() {
            self.reset_start_time();
        }

        if self.debug() {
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

        BaseKernelSubclass::initialize_bundles(self.subclass(), self)?;
        BaseKernelSubclass::initialize_container(self.subclass(), self)?;

        let container = self.container()?;

        if container.has_parameter("kernel.trusted_hosts") {
            let trusted_hosts = container.get_parameter("kernel.trusted_hosts")?;
            if trusted_hosts.is_truthy() {
                let hosts = match &trusted_hosts {
                    Value::Array(array) => strings_of(array),
                    other => split_trusted_hosts(&string_of(other)),
                };
                Request::set_trusted_hosts(hosts).map_err(|e| from_foundation(&e))?;
            }
        }

        if container.has_parameter("kernel.trusted_proxies")
            && container.has_parameter("kernel.trusted_headers")
        {
            let trusted_proxies = container.get_parameter("kernel.trusted_proxies")?;
            if trusted_proxies.is_truthy() {
                let mut trusted_headers = container.get_parameter("kernel.trusted_headers")?;

                if let Value::String(headers) = &trusted_headers {
                    trusted_headers = Value::Array(PhpArray::list(
                        explode_trim(&headers.to_string_lossy())
                            .into_iter()
                            .map(Value::from),
                    ));
                }

                let trusted_header_set = match &trusted_headers {
                    Value::Array(headers) => {
                        let mut set = 0;
                        for header in strings_of(headers) {
                            let name = header.to_ascii_uppercase().replace('-', "_");
                            let Some(constant) = header_constant(&name) else {
                                return Err(global(
                                    "InvalidArgumentException",
                                    format!("The trusted header \"{header}\" is not supported."),
                                ));
                            };
                            set |= constant;
                        }
                        set
                    }
                    Value::Null => {
                        Request::HEADER_X_FORWARDED_FOR
                            | Request::HEADER_X_FORWARDED_PORT
                            | Request::HEADER_X_FORWARDED_PROTO
                    }
                    other => php2rs_compatibility_tools::value::ops::to_int(other),
                };

                let mut proxies = match &trusted_proxies {
                    Value::Array(array) => strings_of(array),
                    other => explode_trim(&string_of(other)),
                };
                if let Some(proxy) = proxies.iter_mut().find(|proxy| *proxy == "REMOTE_ADDR") {
                    // $_SERVER['REMOTE_ADDR'] ?? ''
                    *proxy = with_globals(|g| {
                        g.server
                            .get(&Key::from("REMOTE_ADDR"))
                            .map_or_else(String::new, string_of)
                    });
                    self.subclass().state().remote_addr_trusted_proxy =
                        Some(PhpString::from(proxy.as_str()));
                }
                Request::set_trusted_proxies(proxies, trusted_header_set)
                    .map_err(|e| from_foundation(&e))?;
            }
        }
        Ok(())
    }
}

impl<K: KernelSubclass> HttpKernelInterface for AppKernel<K> {
    fn handle(
        &self,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.handle_request(request, request_type, catch)
    }

    fn as_terminable_kernel(&self) -> Option<&dyn TerminableInterface> {
        Some(self)
    }
}

impl<K: KernelSubclass> TerminableInterface for AppKernel<K> {
    fn terminate(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        self.terminate_request(request, response)
    }
}

/// `RebootableInterface`: allows the kernel to be rebooted using a
/// temporary cache directory.
pub trait RebootableInterface {
    /// `reboot($warmupDir)`: `None` reboots in the regular build
    /// directory.
    fn reboot(&self, warmup_dir: Option<&str>) -> Result<()>;
}

impl<K: KernelSubclass> RebootableInterface for AppKernel<K> {
    fn reboot(&self, warmup_dir: Option<&str>) -> Result<()> {
        KernelMethods::reboot(self, warmup_dir)
    }
}

/// `KernelInterface`: the `DependencyInjection` kernel that handles
/// requests. `registerContainerConfiguration($loader)` is the
/// subclass's hook ([`KernelSubclass::register_container_configuration`]),
/// which also gets the container the loader fills.
pub trait KernelInterface: HttpKernelInterface + BaseKernelInterface {
    /// `registerBundles()`.
    fn register_bundles(&self) -> Result<Vec<Arc<dyn BaseBundleInterface>>>;

    /// `getCharset()`.
    fn get_charset(&self) -> String;

    /// `$kernel instanceof WarmableInterface ? $kernel->warmUp($cacheDir,
    /// $buildDir) : null`: the files to preload, for a kernel that
    /// implements `WarmableInterface`.
    fn warm_up(&self, _cache_dir: &str, _build_dir: Option<&str>) -> Option<Result<Vec<String>>> {
        None
    }

    /// `$kernel instanceof TerminableInterface ? $kernel : null`.
    fn as_terminable(&self) -> Option<&dyn TerminableInterface> {
        None
    }

    /// `$kernel instanceof RebootableInterface ? $kernel : null`.
    fn as_rebootable(&self) -> Option<&dyn RebootableInterface> {
        None
    }
}

impl<K: KernelSubclass> KernelInterface for AppKernel<K> {
    fn as_terminable(&self) -> Option<&dyn TerminableInterface> {
        Some(self)
    }

    fn as_rebootable(&self) -> Option<&dyn RebootableInterface> {
        Some(self)
    }

    fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Option<Result<Vec<String>>> {
        self.subclass()
            .subclass()
            .warm_up(self, cache_dir, build_dir)
    }

    fn register_bundles(&self) -> Result<Vec<Arc<dyn BaseBundleInterface>>> {
        self.subclass().subclass().register_bundles(self)
    }

    fn get_charset(&self) -> String {
        KernelMethods::get_charset(self)
    }
}

#[cfg(test)]
mod tests {
    use super::split_trusted_hosts;

    #[test]
    fn trusted_hosts_split_outside_braces() {
        assert_eq!(
            split_trusted_hosts("^a{2,3}.com$, ^b{2,}.com$"),
            ["^a{2,3}.com$", "^b{2,}.com$"]
        );
        assert_eq!(split_trusted_hosts(" a ,b "), [" a", "b "]);
        assert_eq!(split_trusted_hosts("a"), ["a"]);
    }
}
