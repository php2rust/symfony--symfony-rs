//! Port of Symfony\Bundle\FrameworkBundle\Tests\Kernel\MicroKernelTraitTest.php.
//! A kernel boots on the compiled `ContainerBuilder`, with the classes of
//! the recorded install (`kernel_recorded.rs`) and the run-time classes
//! this port has, and handles requests with the controllers of the
//! declared program (`symfony_http_kernel::program`). The kernel is its
//! own `kernel.exception` subscriber through
//! `MicroKernelSubclass::call_listener`. `#[Route]` attribute routes are
//! read from the declared kernel classes; a closure controller is a
//! `ClosureObject` bound to the kernel value. The test that boots a debug
//! kernel is pending.
//!
//! Upstream: symfony/framework-bundle Tests/Kernel/MicroKernelTraitTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_config::definition::ConfigurableInterface;
use symfony_config::definition::configurator::DefinitionConfigurator;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::InvalidBehavior;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata, Visibility,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::{ConfigurableExtensionInterface, ExtensionInterface};
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, AbstractKernel, BundleClasses, BundleInterface,
    KernelInterface as _, KernelSubclass as _,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{ClosureLoader, SharedContainer};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dotenv::Globals;
use symfony_event_dispatcher::EventObject;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult};
use symfony_http_kernel::controller_resolver::{
    Class, ClassRegistry as HttpClassRegistry, ClosureObject, Method,
};
use symfony_http_kernel::event::ExceptionEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable, instance_of};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::program::{self, Program};
use symfony_http_kernel::user_exception::{ExceptionClass, ParentClass, UserException};
use symfony_routing::loader::configurator::RoutingConfigurator;
use symfony_routing::loader::configurator::traits::{AddTrait as _, RouteTrait as _};

/// A directory under the system's temporary one, removed when dropped.
pub(crate) struct TempDir(pub(crate) String);

impl TempDir {
    pub(crate) fn new(name: &str) -> Self {
        let dir = std::env::temp_dir()
            .join(format!("{name}-{}", std::process::id()))
            .to_string_lossy()
            .replace('\\', "/");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `$_SERVER` holding `server`.
fn globals(server: &[(&str, &str)]) -> Arc<Mutex<Globals>> {
    let mut globals = Globals::new();
    for (name, value) in server {
        globals.server.insert(*name, Value::from(*value));
    }
    Arc::new(Mutex::new(globals))
}

pub(crate) fn kernel<K: MicroKernelSubclass>(
    environment: &str,
    subclass: K,
    server: &[(&str, &str)],
) -> Arc<MicroAppKernel<K>> {
    AbstractKernel::with_globals(
        environment,
        false,
        Kernel::wrap(MicroKernel::new(subclass)),
        globals(server),
    )
    .unwrap()
}

/// `$kernel->getKernelParameters()`.
fn parameters<K: MicroKernelSubclass>(kernel: &MicroAppKernel<K>) -> Result<PhpArray> {
    kernel.subclass().get_kernel_parameters(kernel)
}

/// `ConcreteMicroKernel`: its cache directory, and the configuration
/// directory in it.
struct ConcreteMicroKernel {
    cache_dir: String,
    bundles_file: Option<PhpArray>,
    /// The classes of the recorded install and this kernel's, for the
    /// tests that boot it.
    classes: Option<Arc<ClassRegistry>>,
    /// Whether `configureRoutes()` is the trait's (upstream's kernel
    /// overrides it).
    trait_routes: bool,
}

impl ConcreteMicroKernel {
    fn new(dir: &TempDir) -> Self {
        Self {
            cache_dir: dir.0.clone(),
            bundles_file: None,
            classes: None,
            trait_routes: false,
        }
    }

    /// One to boot: the recorded install's classes, with this one's.
    fn bootable(dir: &TempDir) -> Self {
        Self {
            classes: Some(Arc::new(bootable_classes(&[
                concrete_micro_kernel_class(),
                ClassMetadata::class(DANGER).with_parent("RuntimeException"),
            ]))),
            ..Self::new(dir)
        }
    }
}

/// The classes of the recorded framework-bundle install (its versions
/// installed), the run-time classes the port has, and `fixtures`.
pub(crate) fn bootable_classes(fixtures: &[ClassMetadata]) -> ClassRegistry {
    crate::kernel_recorded::install();
    let mut classes = crate::kernel_recorded::classes();
    symfony_dependency_injection::service_locator::register_classes(&mut classes);
    symfony_http_kernel::cache_warmer::register_classes(&mut classes);
    symfony_http_kernel::cache_clearer::register_classes(&mut classes);
    php2rs_rustfony_framework_bundle::secrets::register_classes(&mut classes);
    symfony_routing::dependency_injection::register_classes(&mut classes);
    symfony_dependency_injection::kernel::file_locator::register_classes(&mut classes);
    symfony_dependency_injection::config::run_time::register_classes(&mut classes);
    symfony_dependency_injection::parameter_bag::container_bag_object::register_classes(
        &mut classes,
    );
    symfony_dependency_injection::logger_object::register_classes(&mut classes);
    symfony_dependency_injection::services_resetter::register_classes(&mut classes);
    symfony_http_kernel::debug_handlers_listener::register_classes(&mut classes);
    symfony_http_kernel::log::register_classes(&mut classes);
    php2rs_rustfony_framework_bundle::http_services::register_classes(&mut classes);
    php2rs_rustfony_framework_bundle::request_services::register_classes(&mut classes);
    for fixture in fixtures {
        classes.add_class(fixture.clone());
    }
    classes
}

const CONCRETE_MICRO_KERNEL: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\ConcreteMicroKernel";
const DANGER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\Danger";

fn method(
    name: &str,
    return_type: Option<&str>,
    parameters: Vec<ParameterMetadata>,
) -> MethodMetadata {
    let method = MethodMetadata::public(name).with_parameters(parameters);
    match return_type {
        Some(type_) => method.with_return_type(type_),
        None => method,
    }
}

/// `class ConcreteMicroKernel extends Kernel implements
/// EventSubscriberInterface { use MicroKernelTrait { getKernelParameters
/// as public; } ... }`: its members, as reflection gives them.
fn concrete_micro_kernel_class() -> ClassMetadata {
    let mut class = ClassMetadata::class(CONCRETE_MICRO_KERNEL)
        .with_parent("Symfony\\Component\\HttpKernel\\Kernel")
        .with_interfaces(&["Symfony\\Component\\EventDispatcher\\EventSubscriberInterface"])
        .with_method(method(
            "onKernelException",
            None,
            vec![ParameterMetadata::new(
                "event",
                Some("Symfony\\Component\\HttpKernel\\Event\\ExceptionEvent"),
            )],
        ))
        .with_method(method("halloweenAction", None, vec![]))
        .with_method(method("dangerousAction", None, vec![]))
        .with_method(method("getCacheDir", Some("string"), vec![]))
        .with_method(method("getLogDir", Some("string"), vec![]))
        .with_method(method("getConfigDir", Some("string"), vec![]))
        .with_method(method("__serialize", Some("array"), vec![]))
        .with_method(method(
            "__unserialize",
            Some("void"),
            vec![ParameterMetadata::new("data", Some("array"))],
        ))
        .with_method(
            method(
                "configureRoutes",
                Some("void"),
                vec![ParameterMetadata::new(
                    "routes",
                    Some("Symfony\\Component\\Routing\\Loader\\Configurator\\RoutingConfigurator"),
                )],
            )
            .with_visibility(Visibility::Protected),
        )
        .with_method(
            method(
                "configureContainer",
                Some("void"),
                vec![
                    ParameterMetadata::new(
                        "c",
                        Some("Symfony\\Component\\DependencyInjection\\ContainerBuilder"),
                    ),
                    ParameterMetadata::new(
                        "loader",
                        Some("Symfony\\Component\\Config\\Loader\\LoaderInterface"),
                    ),
                ],
            )
            .with_visibility(Visibility::Protected),
        )
        .with_method(
            method("getSubscribedEvents", Some("array"), vec![])
                .with_static(true)
                .with_returns(Value::Array(php_array![
                    "kernel.exception" => "onKernelException",
                ])),
        )
        .with_method(method("getKernelParameters", Some("array"), vec![]));
    class.traits = vec!["Symfony\\Bundle\\FrameworkBundle\\Kernel\\MicroKernelTrait".to_owned()];
    class
}

impl MicroKernelSubclass for ConcreteMicroKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\ConcreteMicroKernel"
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file; no test asserts it.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(self.cache_dir.clone()))
    }

    fn get_config_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/config", self.cache_dir))
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn bundles_file(&self, _path: &str) -> Option<PhpArray> {
        self.bundles_file.clone()
    }

    /// `configureContainer(ContainerBuilder $c, LoaderInterface $loader)`.
    fn configure_container_type(&self) -> Option<&'static str> {
        Some("Symfony\\Component\\DependencyInjection\\ContainerBuilder")
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        builder: &SharedContainer,
    ) -> Result<()> {
        let mut c = builder.lock().unwrap_or_else(PoisonError::into_inner);
        c.register("logger", Some("Psr\\Log\\NullLogger"))?;
        c.load_from_extension("framework", Some(php_array!["secret" => "$ecret"]))?;

        c.set_parameter("halloween", "Have a great day!")?;
        c.register("halloween", Some("stdClass"))?.set_public(true);
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        self.classes.clone()
    }

    /// `onKernelException(ExceptionEvent $event)`: a response for a
    /// `Danger`.
    fn call_listener(
        &self,
        _kernel: &MicroAppKernel<Self>,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
    ) -> Option<std::result::Result<(), Throwable>> {
        if !method.eq_ignore_ascii_case("onKernelException") {
            return None;
        }
        let event = event.downcast_mut::<ExceptionEvent>()?;
        if instance_of(event.get_throwable().as_ref(), DANGER) {
            let response = Response::new(
                Some(PhpString::from("It's dangerous to go alone. Take this ⚔")),
                200,
                ResponseHeaderBag::empty(),
            );
            match response {
                Ok(response) => event.set_response(Handle::new(response)),
                Err(e) => return Some(Err(Arc::new(e))),
            }
        }
        Some(Ok(()))
    }

    fn configure_routes(
        &self,
        kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        if self.trait_routes {
            return php2rs_rustfony_framework_bundle::kernel::micro::configure_routes(
                self, kernel, routes,
            );
        }
        routes
            .add("halloween", "/")?
            .controller("kernel::halloweenAction")?;
        routes
            .add("danger", "/danger")?
            .controller("kernel::dangerousAction")?;
        Ok(())
    }
}

/// The program the kernel's controllers are: `ConcreteMicroKernel` with
/// `halloweenAction()` (`new Response('halloween')`).
fn concrete_micro_kernel_program() -> Program {
    let mut classes = HttpClassRegistry::new();
    let unbound = Controller::new(|_| {
        Err(PhpException::new(
            PhpClass::Error,
            format!("Non-static method {CONCRETE_MICRO_KERNEL}::halloweenAction() cannot be called statically"),
        )
        .throwable())
    })
    .with_name(format!("{CONCRETE_MICRO_KERNEL}::halloweenAction"));
    let unbound_danger = Controller::new(|_| {
        Err(PhpException::new(
            PhpClass::Error,
            format!("Non-static method {CONCRETE_MICRO_KERNEL}::dangerousAction() cannot be called statically"),
        )
        .throwable())
    })
    .with_name(format!("{CONCRETE_MICRO_KERNEL}::dangerousAction"));
    let danger = Arc::new(
        ExceptionClass::new(DANGER).extends(ParentClass::Builtin(PhpClass::RuntimeException)),
    );
    classes
        .declare_class(
            Class::new(CONCRETE_MICRO_KERNEL)
                .with_method(Method::new("dangerousAction", unbound_danger).with_this(
                    move |_, _| Err(UserException::new(Arc::clone(&danger), "").throwable()),
                ))
                .with_method(Method::new("halloweenAction", unbound).with_this(|_, _| {
                    let response = Response::new(
                        Some(PhpString::from("halloween")),
                        200,
                        ResponseHeaderBag::empty(),
                    )
                    .map_err(|e| Arc::new(e) as Throwable)?;
                    Ok(ControllerResult::Response(Handle::new(response)))
                })),
        )
        .unwrap();
    Program::new(classes, Registry::default())
}

#[test]
fn test() {
    let dir = TempDir::new("sf_micro_kernel_test");
    program::declare(concrete_micro_kernel_program());
    let kernel = kernel("test", ConcreteMicroKernel::bootable(&dir), &[]);
    kernel.boot().unwrap();

    let request: RequestHandle = Handle::new(Request::create("/").unwrap());
    let response = kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .unwrap();

    assert_eq!(
        Some(PhpString::from("halloween")),
        response.with(|r| r.get_content().cloned())
    );
    let container = kernel.get_container().unwrap();
    assert_eq!(
        Value::from("Have a great day!"),
        container.get_parameter("halloween").unwrap()
    );
    let halloween = container
        .get(
            "halloween",
            symfony_dependency_injection::container_interface::InvalidBehavior::Exception,
        )
        .unwrap()
        .unwrap();
    assert_eq!("stdClass", halloween.as_object().unwrap().class());
}

#[test]
fn testAsEventSubscriber() {
    let dir = TempDir::new("sf_micro_kernel_as_event_subscriber");
    program::declare(concrete_micro_kernel_program());
    let kernel = kernel("test", ConcreteMicroKernel::bootable(&dir), &[]);
    kernel.boot().unwrap();

    let request: RequestHandle = Handle::new(Request::create("/danger").unwrap());
    let response = kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .unwrap();

    assert_eq!(
        Some(PhpString::from("It's dangerous to go alone. Take this ⚔")),
        response.with(|r| r.get_content().cloned())
    );
}

#[test]
fn testSecretLoadedFromExtension() {
    let dir = TempDir::new("sf_micro_kernel_secret");
    let kernel = kernel("test", ConcreteMicroKernel::bootable(&dir), &[]);
    kernel.boot().unwrap();

    assert_eq!(
        Value::from("$ecret"),
        kernel
            .get_container()
            .unwrap()
            .get_parameter("kernel.secret")
            .unwrap()
    );
}

const CUSTOM_CONFIG_DIR_KERNEL: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\CustomConfigDirKernel";

/// `class CustomConfigDirKernel extends Kernel { use MicroKernelTrait;
/// ... }`: its project directory, with `config1/config` as its
/// configuration directory.
struct CustomConfigDirKernel {
    project_dir: String,
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for CustomConfigDirKernel {
    fn class(&self) -> &'static str {
        CUSTOM_CONFIG_DIR_KERNEL
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    fn get_cache_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!(
            "{}/var/cache/{}",
            self.project_dir,
            kernel.environment()
        ))
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/var/log", self.project_dir)))
    }

    fn get_config_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/config1/config", self.project_dir))
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    /// What `require` of the `bundles.php` the test writes returns.
    fn bundles_file(&self, _path: &str) -> Option<PhpArray> {
        Some(php_array![FrameworkBundle::CLASS => php_array!["all" => true]])
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

#[test]
fn testOverriddenConfigDirIsUsedToRegisterBundles() {
    let project_dir = TempDir::new("sf_custom_config_dir_");
    let config_dir = format!("{}/config1/config", project_dir.0);
    std::fs::create_dir_all(format!("{config_dir}/packages")).unwrap();
    std::fs::write(
        format!("{config_dir}/bundles.php"),
        "<?php\n\nreturn [\n    Symfony\\Bundle\\FrameworkBundle\\FrameworkBundle::class => ['all' => true],\n];\n",
    )
    .unwrap();
    std::fs::write(
        format!("{config_dir}/packages/framework.yaml"),
        "framework:\n    secret: $ecret\n    http_method_override: false\n    test: true\n",
    )
    .unwrap();

    let mut class = ClassMetadata::class(CUSTOM_CONFIG_DIR_KERNEL)
        .with_parent("Symfony\\Component\\HttpKernel\\Kernel")
        .with_method(method("getProjectDir", Some("string"), vec![]))
        .with_method(method("getCacheDir", Some("string"), vec![]))
        .with_method(method("getLogDir", Some("string"), vec![]))
        .with_method(method("getConfigDir", Some("string"), vec![]));
    class.traits = vec!["Symfony\\Bundle\\FrameworkBundle\\Kernel\\MicroKernelTrait".to_owned()];
    let kernel = kernel(
        "test",
        CustomConfigDirKernel {
            project_dir: project_dir.0.clone(),
            classes: Arc::new(bootable_classes(&[class])),
        },
        &[],
    );

    kernel.boot().unwrap();

    assert_eq!(
        Value::from("$ecret"),
        kernel
            .get_container()
            .unwrap()
            .get_parameter("kernel.secret")
            .unwrap()
    );
}

#[test]
fn testGetShareDirDisabledByEnv() {
    let dir = TempDir::new("sf_micro_kernel_share_off");
    let kernel = kernel(
        "test",
        ConcreteMicroKernel::new(&dir),
        &[("APP_SHARE_DIR", "false")],
    );

    assert_eq!(None, kernel.get_share_dir());

    let parameters = parameters(&kernel).unwrap();
    assert!(parameters.get(&"kernel.share_dir".into()).is_none());
}

#[test]
fn testGetShareDirCustomPathFromEnv() {
    let dir = TempDir::new("sf_micro_kernel_share_env");
    // sys_get_temp_dir(): no trailing separator.
    let temp = std::env::temp_dir()
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_owned();
    let kernel = kernel(
        "test",
        ConcreteMicroKernel::new(&dir),
        &[("APP_SHARE_DIR", temp.as_str())],
    );

    let expected = format!("{}/test", temp.trim_end_matches('/'));
    assert_eq!(Some(expected.clone()), kernel.get_share_dir());

    let parameters = parameters(&kernel).unwrap();
    let share_dir = parameters
        .get(&"kernel.share_dir".into())
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap();
    let realpath = |p: &str| std::fs::canonicalize(p).ok();
    assert_eq!(realpath(&expected), realpath(&share_dir));
}

/// The mock `framework` extension.
struct FrameworkExtensionMock;

impl ExtensionInterface for FrameworkExtensionMock {
    fn load(&self, _configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn class(&self) -> &'static str {
        "Mock_ExtensionInterface"
    }

    fn get_alias(&self) -> String {
        "framework".to_owned()
    }
}

#[test]
fn testRoutingRouteLoaderTagIsAdded() {
    let dir = TempDir::new("sf_micro_kernel_route_loader");
    let mut container = ContainerBuilder::new();
    container.register_extension(Arc::new(FrameworkExtensionMock));
    let container: SharedContainer = Arc::new(Mutex::new(container));
    let kernel = kernel("test", ConcreteMicroKernel::new(&dir), &[]);
    let loader: Arc<dyn LoaderInterface> = ClosureLoader::new(container.clone(), None);

    kernel
        .subclass()
        .register_container_configuration(&kernel, &container, &loader)
        .unwrap();

    let container = container.lock().unwrap();
    let definition = container.get_definition("kernel").unwrap();
    assert!(definition.has_tag("routing.route_loader"));
}

#[test]
fn testGetKernelParameters() {
    let dir = TempDir::new("sf_micro_kernel_parameters");
    let kernel = kernel("test", ConcreteMicroKernel::new(&dir), &[]);

    let parameters = parameters(&kernel).unwrap();

    assert_eq!(
        Some(&Value::from(format!("{}/config", dir.0))),
        parameters.get(&".kernel.config_dir".into())
    );
    assert_eq!(
        Some(&Value::from("UTF-8")),
        parameters.get(&"kernel.charset".into())
    );
    assert_eq!(
        Some(&Value::Array(PhpArray::list([Value::from("test")]))),
        parameters.get(&".container.known_envs".into())
    );
    assert_eq!(
        Some(&Value::Array(php_array![
            FrameworkBundle::CLASS => php_array!["all" => true],
        ])),
        parameters.get(&".kernel.bundles_definition".into())
    );
}

#[test]
fn testGetKernelParametersPopulatesBundleMetadataNamespace() {
    let dir = TempDir::new("sf_micro_kernel_namespace");
    let kernel = kernel("test", ConcreteMicroKernel::new(&dir), &[]);

    kernel.subclass().initialize_bundles(&kernel).unwrap();

    let parameters = parameters(&kernel).unwrap();

    let Some(Value::Array(metadata)) = parameters.get(&"kernel.bundles_metadata".into()) else {
        panic!("kernel.bundles_metadata");
    };
    let Some(Value::Array(framework)) = metadata.get(&"FrameworkBundle".into()) else {
        panic!("FrameworkBundle");
    };
    assert_eq!(
        Some(&Value::from("Symfony\\Bundle\\FrameworkBundle")),
        framework.get(&"namespace".into())
    );
    assert!(framework.get(&"path".into()).is_some());
}

#[test]
fn testGetKernelParametersWithBundlesFile() {
    let dir = TempDir::new("sf_micro_kernel_bundles_file");
    let config_dir = format!("{}/config", dir.0);
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        format!("{config_dir}/bundles.php"),
        "<?php\nreturn [\n    'Symfony\\Bundle\\FrameworkBundle\\FrameworkBundle' => ['all' => true],\n    'TestBundle' => ['test' => true, 'dev' => true],\n];",
    )
    .unwrap();
    let mut subclass = ConcreteMicroKernel::new(&dir);
    // What `require` of that file returns.
    subclass.bundles_file = Some(php_array![
        FrameworkBundle::CLASS => php_array!["all" => true],
        "TestBundle" => php_array!["test" => true, "dev" => true],
    ]);
    let kernel = kernel("test", subclass, &[]);

    let parameters = parameters(&kernel).unwrap();

    assert_eq!(
        Some(&Value::Array(PhpArray::list([
            Value::from("test"),
            Value::from("dev"),
        ]))),
        parameters.get(&".container.known_envs".into())
    );
    let mut expected = PhpArray::new();
    for class in [
        "DependencyInjection\\Kernel\\ServicesBundle",
        "Console\\ConsoleBundle",
        "Routing\\RouterBundle",
        "Cache\\CacheBundle",
        "Asset\\AssetBundle",
        "Serializer\\SerializerBundle",
        "Validator\\ValidationBundle",
        "Translation\\TranslationBundle",
        "WebLink\\WebLinkBundle",
        "Lock\\LockBundle",
        "Messenger\\MessengerBundle",
        "Semaphore\\SemaphoreBundle",
        "Workflow\\WorkflowBundle",
        "RemoteEvent\\RemoteEventBundle",
        "HtmlSanitizer\\HtmlSanitizerBundle",
        "TypeInfo\\TypeInfoBundle",
        "PropertyAccess\\PropertyAccessBundle",
        "PropertyInfo\\PropertyInfoBundle",
        "Uid\\UidBundle",
        "Scheduler\\SchedulerBundle",
        "JsonStreamer\\JsonStreamerBundle",
        "AssetMapper\\AssetMapperBundle",
        "RateLimiter\\RateLimiterBundle",
        "Webhook\\WebhookBundle",
        "HttpClient\\HttpClientBundle",
        "Mailer\\MailerBundle",
        "Notifier\\NotifierBundle",
        "Process\\ProcessBundle",
        "JsonPath\\JsonPathBundle",
        "Mime\\MimeBundle",
        "ObjectMapper\\ObjectMapperBundle",
        "KeyManagement\\KeyManagementBundle",
        "JsonSchema\\JsonSchemaBundle",
    ] {
        expected.insert(
            Key::from(format!("Symfony\\Component\\{class}")),
            php_array!["all" => true].into(),
        );
    }
    expected.insert(
        Key::from(FrameworkBundle::CLASS),
        php_array!["all" => true].into(),
    );
    expected.insert(
        Key::from("TestBundle"),
        php_array!["test" => true, "dev" => true].into(),
    );
    assert_eq!(
        Some(&Value::Array(expected)),
        parameters.get(&".kernel.bundles_definition".into())
    );
}

/// `AllowedEnvsKernel`.
struct AllowedEnvsKernel {
    allowed_envs: Vec<String>,
    temp_dir: String,
}

impl MicroKernelSubclass for AllowedEnvsKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\AllowedEnvsKernel"
    }

    fn get_allowed_envs(&self) -> Vec<String> {
        self.allowed_envs.clone()
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file; no test asserts it.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.temp_dir.clone())
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn get_cache_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!(
            "{}/sf_allowed_envs_kernel/{}",
            self.temp_dir,
            kernel.environment()
        ))
    }
}

fn allowed_envs_kernel(environment: &str, dir: &TempDir) -> Arc<MicroAppKernel<AllowedEnvsKernel>> {
    kernel(
        environment,
        AllowedEnvsKernel {
            allowed_envs: vec!["dev".to_owned(), "test".to_owned(), "prod".to_owned()],
            temp_dir: dir.0.clone(),
        },
        &[],
    )
}

#[test]
fn testAllowedEnvsRestrictsKnownEnvs() {
    let dir = TempDir::new("sf_allowed_envs_prod");
    let kernel = allowed_envs_kernel("prod", &dir);

    let parameters = parameters(&kernel).unwrap();

    assert_eq!(
        Some(&Value::Array(PhpArray::list([
            Value::from("dev"),
            Value::from("test"),
            Value::from("prod"),
        ]))),
        parameters.get(&".container.known_envs".into())
    );
}

#[test]
fn testAllowedEnvsThrowsWhenCurrentEnvNotAllowed() {
    let dir = TempDir::new("sf_allowed_envs_staging");
    let kernel = allowed_envs_kernel("staging", &dir);

    let error = parameters(&kernel).unwrap_err();

    assert_eq!("InvalidArgumentException", error.class());
    assert_eq!(
        "The environment \"staging\" is not registered as allowed by \"Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\AllowedEnvsKernel::getAllowedEnvs()\".",
        error.message()
    );
}

/// `EnvDirKernel::class`.
const ENV_DIR_KERNEL: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\EnvDirKernel";

/// `EnvDirKernel`.
struct EnvDirKernel {
    project_dir: String,
    /// The classes, for a kernel that boots.
    classes: Option<Arc<ClassRegistry>>,
}

impl EnvDirKernel {
    fn new(project_dir: impl Into<String>) -> Self {
        Self {
            project_dir: project_dir.into(),
            classes: None,
        }
    }

    /// `new EnvDirKernel($projectDir, true)`, which can boot.
    fn debug(project_dir: &str) -> Arc<MicroAppKernel<Self>> {
        let mut class = ClassMetadata::class(ENV_DIR_KERNEL)
            .with_parent("Symfony\\Component\\HttpKernel\\Kernel");
        class.traits =
            vec!["Symfony\\Bundle\\FrameworkBundle\\Kernel\\MicroKernelTrait".to_owned()];
        let subclass = Self {
            project_dir: project_dir.to_owned(),
            classes: Some(Arc::new(bootable_classes(&[class]))),
        };
        AbstractKernel::with_globals(
            "test",
            true,
            Kernel::wrap(MicroKernel::new(subclass)),
            globals(&[]),
        )
        .unwrap()
    }
}

impl MicroKernelSubclass for EnvDirKernel {
    fn class(&self) -> &'static str {
        ENV_DIR_KERNEL
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        console_bundle_classes()
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        self.classes.clone()
    }
}

#[test]
fn testRelativeEnvDirsAreResolvedFromProjectDir() {
    let project_dir = std::env::temp_dir()
        .join("sf_env_dir_kernel")
        .to_string_lossy()
        .replace('\\', "/");
    let kernel = kernel(
        "test",
        EnvDirKernel::new(project_dir.as_str()),
        &[
            ("APP_CACHE_DIR", "var/custom-cache"),
            ("APP_BUILD_DIR", "var/custom-build"),
            ("APP_SHARE_DIR", "var/custom-share"),
        ],
    );

    assert_eq!(
        format!("{project_dir}/var/custom-cache/test"),
        kernel.get_cache_dir()
    );
    assert_eq!(
        format!("{project_dir}/var/custom-build/test"),
        kernel.get_build_dir()
    );
    assert_eq!(
        Some(format!("{project_dir}/var/custom-share/test")),
        kernel.get_share_dir()
    );
}

/// The bundle classes of an install with symfony/console.
fn console_bundle_classes() -> BundleClasses {
    BundleClasses::new().with(
        symfony_console_dependency_injection::CONSOLE_BUNDLE,
        symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
        || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
    )
}

/// A project directory with an empty `config/`.
fn project_dir(name: &str) -> TempDir {
    let dir = TempDir::new(name);
    std::fs::create_dir_all(format!("{}/config", dir.0)).unwrap();
    dir
}

/// Not upstream's any more: a `%` in the project's path is kept.
#[test]
fn a_percent_sign_in_the_project_dir_is_kept() {
    let dir = project_dir("sf_micro_kernel_%2Fpercent%2F");
    let kernel = EnvDirKernel::debug(&dir.0);

    kernel.boot().unwrap();

    assert!(std::path::Path::new(&format!("{}/config/reference.php", dir.0)).is_file());
}

/// Upstream's first kernel has a `config/services.php` and a
/// `config/routes.php` that do nothing: here there are no such files.
#[test]
fn testAddingYamlConfigNextToPhpConfigInvalidatesTheCaches() {
    let router = |kernel: &MicroAppKernel<EnvDirKernel>| {
        kernel
            .get_container()
            .unwrap()
            .get("router", InvalidBehavior::Exception)
            .unwrap()
            .unwrap()
    };
    let dir = project_dir("sf_micro_kernel_yaml_config");
    let kernel = EnvDirKernel::debug(&dir.0);
    kernel.boot().unwrap();
    let Value::Object(object) = router(&kernel) else {
        panic!("the router");
    };
    let not_found = object
        .call_method("match", &[Value::from("/foo")])
        .unwrap()
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Routing\\Exception\\ResourceNotFoundException",
        not_found.class
    );
    kernel.shutdown().unwrap();

    std::fs::write(
        format!("{}/config/routes.yaml", dir.0),
        "foo:\n    path: /foo\n",
    )
    .unwrap();

    let kernel = EnvDirKernel::debug(&dir.0);
    kernel.boot().unwrap();

    let Value::Object(object) = router(&kernel) else {
        panic!("the router");
    };
    let parameters = object
        .call_method("match", &[Value::from("/foo")])
        .unwrap()
        .unwrap();
    assert_eq!(
        Some(&Value::from("foo")),
        parameters.as_array().and_then(|p| p.get(&"_route".into()))
    );
}

/// The kernel of testDefaultLoggerIsResetBetweenRequests: the
/// `framework` extension and a public alias of the default logger.
struct DefaultLoggerKernel {
    dir: String,
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for DefaultLoggerKernel {
    fn class(&self) -> &'static str {
        ENV_DIR_KERNEL
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.dir.clone())
    }

    fn bundle_classes(&self) -> BundleClasses {
        console_bundle_classes()
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        c: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        c.extension("framework", PhpArray::new(), false)?;
        let _ = c.services()?.alias("test.logger", "logger")?.public();
        Ok(())
    }
}

/// The line of the logged error goes to the standard error (upstream
/// gives `error_log` the null device).
#[test]
fn testDefaultLoggerIsResetBetweenRequests() {
    let dir = TempDir::new("default_logger");
    let subclass = DefaultLoggerKernel {
        dir: dir.0.clone(),
        classes: Arc::new(bootable_classes(&[ClassMetadata::class(ENV_DIR_KERNEL)
            .with_parent("Symfony\\Component\\HttpKernel\\Kernel")])),
    };
    let kernel = kernel("test", subclass, &[]);
    kernel.boot().unwrap();
    let container = kernel.get_container().unwrap();
    let get = |id: &str| {
        container
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap()
    };

    let logger = get("test.logger");
    let object = logger.as_object().unwrap();
    assert_eq!(symfony_http_kernel::log::LOGGER, object.class());
    object.call_method("enableDebug", &[]).unwrap().unwrap();
    logger_of(&logger).unwrap().error(
        "An error of the previous request",
        psr_log::Context::default(),
    );
    let debug_logger = symfony_http_kernel::log::debug_logger_of(&logger).unwrap();
    assert_eq!(1, debug_logger.get_logs(None).len());

    get("services_resetter")
        .as_object()
        .unwrap()
        .call_method("reset", &[])
        .unwrap()
        .unwrap();

    assert_eq!(Vec::<PhpArray>::new(), debug_logger.get_logs(None));
    assert_eq!(0, debug_logger.count_errors(None));
}

/// `InnerBundle::class`.
const INNER_BUNDLE: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\InnerBundle";

/// `class InnerBundle extends AbstractBundle` (the DI component's).
struct InnerBundle;

impl ConfigurableInterface for InnerBundle {
    fn configure(
        &self,
        _: &DefinitionConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        file!().as_bytes().to_vec()
    }
}

impl ConfigurableExtensionInterface for InnerBundle {
    fn prepend_extension(&self, _: &ContainerConfigurator, _: &SharedContainer) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        _: &PhpArray,
        _: &ContainerConfigurator,
        _: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }
}

impl AbstractBundleSubclass for InnerBundle {}

/// `InnerBundleKernel`.
struct InnerBundleKernel {
    dir: String,
}

impl MicroKernelSubclass for InnerBundleKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\InnerBundleKernel"
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.dir.clone())
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![Arc::new(AbstractBundle::new(
            INNER_BUNDLE,
            InnerBundle,
        ))])
    }
}

#[test]
fn testGetKernelParametersListsInnerBundleClass() {
    let dir = TempDir::new("sf_inner_bundle_kernel");
    let kernel = kernel("test", InnerBundleKernel { dir: dir.0.clone() }, &[]);

    kernel.subclass().initialize_bundles(&kernel).unwrap();

    let parameters = parameters(&kernel).unwrap();
    let bundles = parameters
        .get(&"kernel.bundles".into())
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(
        Some(&Value::from(INNER_BUNDLE)),
        bundles.get(&"InnerBundle".into())
    );
}

/// `registerBundles()` without a bundles file gives `FrameworkBundle`.
#[test]
fn register_bundles_without_a_bundles_file_gives_the_framework_bundle() {
    let dir = TempDir::new("sf_micro_kernel_register_bundles");
    let kernel = kernel("test", ConcreteMicroKernel::new(&dir), &[]);

    let bundles = kernel.subclass().register_bundles(&kernel).unwrap();

    assert_eq!(
        vec![FrameworkBundle::CLASS.to_owned()],
        bundles
            .iter()
            .map(|b| b.class().to_owned())
            .collect::<Vec<_>>()
    );
}

/// `getLogDir()`: `$_SERVER['APP_LOG_DIR']` as it is, else the project's
/// `var/log` (`Kernel`'s).
#[test]
fn get_log_dir_reads_app_log_dir() {
    let with_env = kernel(
        "test",
        EnvDirKernel::new("/project"),
        &[("APP_LOG_DIR", "relative/logs")],
    );
    assert_eq!(Some("relative/logs".to_owned()), with_env.get_log_dir());

    let without = kernel("test", EnvDirKernel::new("/project"), &[]);
    assert_eq!(Some("/project/var/log".to_owned()), without.get_log_dir());
}

/// The closure `registerContainerConfiguration()` loads: the router's
/// resource and the `kernel` service's tags.
#[test]
fn register_container_configuration_configures_the_router_and_kernel() {
    let dir = TempDir::new("sf_micro_kernel_router");
    let mut container = ContainerBuilder::new();
    container.register_extension(Arc::new(FrameworkExtensionMock));
    let container: SharedContainer = Arc::new(Mutex::new(container));
    let kernel = kernel("test", ConcreteMicroKernel::new(&dir), &[]);
    let loader: Arc<dyn LoaderInterface> = ClosureLoader::new(container.clone(), None);

    kernel
        .subclass()
        .register_container_configuration(&kernel, &container, &loader)
        .unwrap();

    let mut container = container.lock().unwrap();
    let definition = container.get_definition("kernel").unwrap();
    assert!(definition.has_tag("controller.service_arguments"));
    assert!(definition.is_autoconfigured());
    assert_eq!(
        vec![
            Value::Array(php_array!["secret" => "$ecret"]),
            Value::Array(php_array![
                "router" => php_array![
                    "resource" => "kernel::loadRoutes",
                    "type" => "service",
                ],
            ])
        ],
        container.get_extension_config("framework")
    );
}

/// Not upstream's: `FrameworkBundle`'s `Console\Application` runs `list`
/// on a booted kernel: the kernel's command loader (lazy commands), its
/// `event_dispatcher` service with its listeners (`DebugHandlersListener`,
/// `ErrorListener` and `SuggestMissingPackageSubscriber` on the console
/// events) and the base application's descriptor.
#[test]
fn console_application_runs_list_on_a_booted_kernel() {
    let dir = TempDir::new("sf_micro_kernel_console_list");
    let kernel = kernel("test", ConcreteMicroKernel::bootable(&dir), &[]);
    let mut application =
        php2rs_rustfony_framework_bundle::console::Application::new(kernel).unwrap();
    let mut input = symfony_console::input::input::Input::array(php_array!["list"], None).unwrap();
    let mut output = symfony_console::output::output::BufferedOutput::new(None, false, None);

    assert_eq!(0, application.do_run(&mut input, &mut output).unwrap());

    let display = output.fetch();
    assert!(
        display.starts_with("Symfony 8.2 (env: test, debug: false)\n"),
        "{display}"
    );
    for line in [
        "  -e, --env=ENV         The Environment name. [default: \"test\"]",
        "      --no-debug        Switch off debug mode.",
        "  cache:clear                 Clear the cache",
        "  debug:container             Display current services for an application",
        "  secrets:set                 Set a secret in the vault",
    ] {
        assert!(display.contains(&format!("{line}\n")), "{line}\n{display}");
    }
}

/// Not upstream's: `cache:warmup`, with and without
/// `--no-optional-warmers`, through `Console\Application` on a booted
/// kernel gives PHP's output (`tests/data/cache_warmup.json`,
/// `oracle/recorders/framework_bundle_cache_warmup.php`). Without the
/// option, the optional `router.cache_warmer` warms the `router`
/// service, which loads the kernel's routes.
#[test]
fn cache_warmup_command_warms_a_booted_kernel() {
    let recorded: serde_json::Value =
        serde_json::from_str(include_str!("data/cache_warmup.json")).unwrap();
    let cases = recorded.as_array().unwrap();
    assert_eq!(cases.len(), 2);
    for case in cases {
        let options = case["options"].as_array().unwrap();
        let dir = TempDir::new(&format!("sf_micro_kernel_cache_warmup_{}", options.len()));
        let kernel = kernel("test", ConcreteMicroKernel::bootable(&dir), &[]);
        let mut application =
            php2rs_rustfony_framework_bundle::console::Application::new(kernel).unwrap();
        let mut arguments = php_array!["command" => "cache:warmup"];
        for option in options {
            arguments.insert(option.as_str().unwrap(), Value::Bool(true));
        }
        let mut input = symfony_console::input::input::Input::array(arguments, None).unwrap();
        let mut output = symfony_console::output::output::BufferedOutput::new(None, false, None);

        let code = application.do_run(&mut input, &mut output).unwrap();

        assert_eq!(Some(code), case["code"].as_i64(), "{options:?}");
        assert_eq!(
            output.fetch(),
            case["output"].as_str().unwrap(),
            "{options:?}"
        );
    }
}

/// Not upstream's: a booted kernel's `router` service loads the routes
/// of `config/routes.yaml` through `kernel::loadRoutes` (the container
/// loader, the kernel's `configureRoutes()`, the YAML loader), resolves
/// the container parameters in them, and matches and generates with
/// them.
#[test]
fn booted_kernel_router_loads_config_routes() {
    let dir = TempDir::new("sf_micro_kernel_router_routes");
    std::fs::create_dir_all(format!("{}/config", dir.0)).unwrap();
    std::fs::write(
        format!("{}/config/routes.yaml", dir.0),
        "hello:\n    path: /hello/{name}\n    defaults: { env: '%kernel.environment%' }\n    requirements: { name: '\\w+' }\n",
    )
    .unwrap();
    let subclass = ConcreteMicroKernel {
        trait_routes: true,
        ..ConcreteMicroKernel::bootable(&dir)
    };
    let kernel = kernel("test", subclass, &[]);
    kernel.boot().unwrap();

    let router = kernel
        .get_container()
        .unwrap()
        .get(
            "router",
            symfony_dependency_injection::container_interface::InvalidBehavior::Exception,
        )
        .unwrap()
        .unwrap();
    let Value::Object(router) = router else {
        panic!("router: {router:?}");
    };
    assert_eq!(
        "Symfony\\Component\\Routing\\DependencyInjection\\Router",
        router.class()
    );

    let matched = router
        .call_method("match", &[Value::from("/hello/world")])
        .unwrap()
        .unwrap();
    assert!(
        php2rs_compatibility_tools::value::vectors::phpunit_equals(
            &Value::Array(php_array!["env" => "test", "name" => "world", "_route" => "hello"]),
            &matched
        ),
        "{matched:?}"
    );

    let url = router
        .call_method(
            "generate",
            &[
                Value::from("hello"),
                Value::Array(php_array!["name" => "you"]),
            ],
        )
        .unwrap()
        .unwrap();
    assert_eq!(Value::from("/hello/you"), url);

    let missing = router
        .call_method("match", &[Value::from("/nope")])
        .unwrap()
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Routing\\Exception\\ResourceNotFoundException",
        missing.class
    );
}

/// Not upstream's: in web mode (`APP_RUNTIME_MODE=web=1`, as a
/// `WebTestCase` client runs), a request no route matches gives
/// `ErrorListener`'s 404 page, made by `error_controller` with
/// `HtmlErrorRenderer` (not debug). The kernel here is not an event
/// subscriber: a kernel's own listeners are not ported.
#[test]
fn booted_kernel_renders_the_error_page_of_a_missing_route() {
    let dir = TempDir::new("sf_micro_kernel_not_found");
    program::declare(concrete_micro_kernel_program());
    let mut class = concrete_micro_kernel_class();
    class.interfaces.clear();
    let subclass = ConcreteMicroKernel {
        classes: Some(Arc::new(bootable_classes(&[class]))),
        ..ConcreteMicroKernel::new(&dir)
    };
    let kernel = kernel("test", subclass, &[("APP_RUNTIME_MODE", "web=1")]);
    kernel.boot().unwrap();

    let request: RequestHandle = Handle::new(Request::create("/nope").unwrap());
    let response = kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .unwrap();

    assert_eq!(404, response.with(Response::get_status_code));
    let content = response.with(|r| r.get_content().cloned()).unwrap();
    let content = String::from_utf8_lossy(content.as_bytes());
    assert!(
        content.contains("<title>An Error Occurred: Not Found</title>"),
        "{content}"
    );
    assert!(
        content.contains("The server returned a \"404 Not Found\"."),
        "{content}"
    );
}

const DEFAULT_KERNEL: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\DefaultKernel";

/// `DefaultKernel`: the trait's defaults, with upstream's `default/`
/// directory as its project (`config/bundles.php`, `routes.yaml`,
/// `services.yaml`), and `__invoke()` as its controller.
struct DefaultKernel {
    project_dir: String,
    cache_dir: String,
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for DefaultKernel {
    fn class(&self) -> &'static str {
        DEFAULT_KERNEL
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(self.cache_dir.clone()))
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    /// `config/bundles.php`: `[FrameworkBundle::class => ['all' => true]]`.
    fn bundles_file(&self, path: &str) -> Option<PhpArray> {
        path.ends_with("/config/bundles.php").then(|| {
            php_array![
                "Symfony\\Bundle\\FrameworkBundle\\FrameworkBundle" => php_array!["all" => true],
            ]
        })
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `DefaultKernel`'s program: `__invoke()` is `new Response('OK')`.
fn default_kernel_program() -> Program {
    let mut classes = HttpClassRegistry::new();
    let unbound = Controller::new(|_| {
        Err(PhpException::new(
            PhpClass::Error,
            format!("Non-static method {DEFAULT_KERNEL}::__invoke() cannot be called statically"),
        )
        .throwable())
    })
    .with_name(format!("{DEFAULT_KERNEL}::__invoke"));
    classes
        .declare_class(Class::new(DEFAULT_KERNEL).with_method(
            Method::new("__invoke", unbound).with_this(|_, _| {
                let response =
                    Response::new(Some(PhpString::from("OK")), 200, ResponseHeaderBag::empty())
                        .map_err(|e| Arc::new(e) as Throwable)?;
                Ok(ControllerResult::Response(Handle::new(response)))
            }),
        ))
        .unwrap();
    Program::new(classes, Registry::default())
}

#[test]
fn testDefaultKernel() {
    let project_dir = format!(
        "{}/../../upstream/symfony/framework-bundle/Tests/Kernel/default",
        env!("CARGO_MANIFEST_DIR")
    )
    .replace('\\', "/");
    if !std::path::Path::new(&project_dir).is_dir() {
        eprintln!("skipped: upstream/ is not fetched ({project_dir})");
        return;
    }
    let dir = TempDir::new("sf_default_kernel");
    program::declare(default_kernel_program());
    let mut class = ClassMetadata::class(DEFAULT_KERNEL)
        .with_parent("Symfony\\Component\\HttpKernel\\Kernel")
        .with_method(method(
            "__invoke",
            Some("Symfony\\Component\\HttpFoundation\\Response"),
            vec![],
        ));
    class.traits = vec!["Symfony\\Bundle\\FrameworkBundle\\Kernel\\MicroKernelTrait".to_owned()];
    let subclass = DefaultKernel {
        project_dir,
        cache_dir: dir.0.clone(),
        classes: Arc::new(bootable_classes(&[class])),
    };
    let kernel = kernel("test", subclass, &[]);
    kernel.boot().unwrap();

    assert!(kernel.get_container().unwrap().has("foo_service"));

    let request: RequestHandle = Handle::new(Request::create("/").unwrap());
    let response = kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, false)
        .unwrap();

    assert_eq!(
        Some(PhpString::from("OK")),
        response.with(|r| r.get_content().cloned())
    );
}

const MINIMAL_KERNEL: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\MinimalKernel";
const SIMPLE_KERNEL: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\SimpleKernel";

/// `SimpleKernel extends MinimalKernel`: the trait's defaults, its cache
/// and log directory under the temporary one, and `__invoke()` as its
/// `#[Route('/')]` controller. Its project is upstream's framework-bundle
/// directory (the first one above its file with a `composer.json`).
struct SimpleKernel {
    file: String,
    project_dir: String,
    cache_dir: String,
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for SimpleKernel {
    fn class(&self) -> &'static str {
        SIMPLE_KERNEL
    }

    fn file_name(&self) -> Option<String> {
        Some(self.file.clone())
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(self.cache_dir.clone()))
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `abstract class MinimalKernel extends Kernel { use MicroKernelTrait; }`
/// and `final class SimpleKernel extends MinimalKernel`, with
/// `#[Route('/')] public function __invoke(UrlGeneratorInterface
/// $urlGenerator): Response`.
fn simple_kernel_classes() -> [ClassMetadata; 2] {
    let mut minimal = ClassMetadata::class(MINIMAL_KERNEL)
        .with_parent("Symfony\\Component\\HttpKernel\\Kernel")
        .with_abstract(true);
    minimal.traits = vec!["Symfony\\Bundle\\FrameworkBundle\\Kernel\\MicroKernelTrait".to_owned()];
    let mut invoke = method(
        "__invoke",
        Some("Symfony\\Component\\HttpFoundation\\Response"),
        vec![ParameterMetadata::new(
            "urlGenerator",
            Some("Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface"),
        )],
    );
    invoke.attributes = vec![AttributeMetadata {
        class: "Symfony\\Component\\Routing\\Attribute\\Route".to_owned(),
        arguments: php_array!["/"],
    }];
    let simple = ClassMetadata::class(SIMPLE_KERNEL)
        .with_parent(MINIMAL_KERNEL)
        .with_method(invoke);
    [minimal, simple]
}

/// `SimpleKernel`'s program: `__invoke()` is `new Response('Hello
/// World!')`.
fn simple_kernel_program() -> Program {
    let mut classes = HttpClassRegistry::new();
    let unbound = Controller::new(|_| {
        Err(PhpException::new(
            PhpClass::Error,
            format!("Non-static method {SIMPLE_KERNEL}::__invoke() cannot be called statically"),
        )
        .throwable())
    })
    .with_name(format!("{SIMPLE_KERNEL}::__invoke"))
    .with_parameters([
        symfony_http_kernel::controller::Parameter::new("urlGenerator")
            .typed("Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface"),
    ]);
    classes
        .declare_class(Class::new(SIMPLE_KERNEL).with_method(
            Method::new("__invoke", unbound).with_this(|_, _| {
                let response = Response::new(
                    Some(PhpString::from("Hello World!")),
                    200,
                    ResponseHeaderBag::empty(),
                )
                .map_err(|e| Arc::new(e) as Throwable)?;
                Ok(ControllerResult::Response(Handle::new(response)))
            }),
        ))
        .unwrap();
    Program::new(classes, Registry::default())
}

#[test]
fn testSimpleKernel() {
    let project_dir = format!(
        "{}/../../upstream/symfony/framework-bundle",
        env!("CARGO_MANIFEST_DIR")
    )
    .replace('\\', "/");
    let file = format!("{project_dir}/Tests/Kernel/SimpleKernel.php");
    if !std::path::Path::new(&file).is_file() {
        eprintln!("skipped: upstream/ is not fetched ({file})");
        return;
    }
    let dir = TempDir::new("simple_kernel");
    program::declare(simple_kernel_program());
    let subclass = SimpleKernel {
        file,
        project_dir,
        cache_dir: dir.0.clone(),
        classes: Arc::new(bootable_classes(&simple_kernel_classes())),
    };
    let kernel = kernel("test", subclass, &[]);
    kernel.boot().unwrap();

    let request: RequestHandle = Handle::new(Request::create("/").unwrap());
    let response = kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, false)
        .unwrap();

    assert_eq!(
        Some(PhpString::from("Hello World!")),
        response.with(|r| r.get_content().cloned())
    );
}

const MICRO_KERNEL_TRAIT_TEST: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\MicroKernelTraitTest";
/// The name PHP gives `new class('anonymous_kernel') extends MinimalKernel`
/// (`<parent>@anonymous`, a NUL byte, its file and line).
const ANONYMOUS_KERNEL_PREFIX: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\MinimalKernel@anonymous\0";

/// The upstream framework-bundle directory, `None` when `upstream/` is not
/// fetched.
fn framework_bundle_dir() -> Option<String> {
    let dir = format!(
        "{}/../../upstream/symfony/framework-bundle",
        env!("CARGO_MANIFEST_DIR")
    )
    .replace('\\', "/");
    if std::path::Path::new(&dir).is_dir() {
        Some(dir)
    } else {
        eprintln!("skipped: upstream/ is not fetched ({dir})");
        None
    }
}

/// testAnonymousMicroKernel's `new class('anonymous_kernel') extends
/// MinimalKernel`: `helloAction()`, the `framework` extension and a
/// `logger`, and a `hello` route to `$this->helloAction(...)`.
struct AnonymousKernel {
    class: &'static str,
    file: String,
    project_dir: String,
    cache_dir: String,
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for AnonymousKernel {
    fn class(&self) -> &'static str {
        self.class
    }

    fn file_name(&self) -> Option<String> {
        Some(self.file.clone())
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(self.cache_dir.clone()))
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        c: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        c.extension("framework", PhpArray::new(), false)?;
        c.services()?
            .set(Some("logger"), Some("Psr\\Log\\NullLogger"))?;
        Ok(())
    }

    fn configure_routes(
        &self,
        kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        let this = kernel
            .to_value()
            .map_err(|e| symfony_config::Error::new(symfony_config::Class::Error, e.message()))?;
        let hello = program::current()
            .classes
            .controller(&Value::Array(php_array![this.clone(), "helloAction"]))
            .ok_or_else(|| {
                symfony_config::Error::new(symfony_config::Class::Error, "no helloAction")
            })?;
        let closure = ClosureObject::new(
            "helloAction",
            Some(self.class.to_owned()),
            false,
            Vec::<String>::new(),
            hello,
        )
        .with_this(this);
        routes.add("hello", "/")?.controller(closure.object())?;
        Ok(())
    }
}

/// The anonymous kernel's class, `MinimalKernel` and the test class
/// (`MicroKernelTraitTest.php` is the anonymous class's file: the trait
/// imports its `#[Route]` attributes, it has none).
fn anonymous_kernel_classes(class: &str) -> Vec<ClassMetadata> {
    let mut classes = simple_kernel_classes().to_vec();
    classes.truncate(1);
    classes.push(
        ClassMetadata::class(class)
            .with_parent(MINIMAL_KERNEL)
            .with_method(method(
                "helloAction",
                Some("Symfony\\Component\\HttpFoundation\\Response"),
                vec![],
            )),
    );
    classes.push(ClassMetadata::class(MICRO_KERNEL_TRAIT_TEST));
    classes
}

/// The anonymous kernel's program: `helloAction()` is `new
/// Response('Hello World!')`.
fn anonymous_kernel_program(class: &'static str) -> Program {
    let mut classes = HttpClassRegistry::new();
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(
            PhpClass::Error,
            format!("Non-static method {class}::helloAction() cannot be called statically"),
        )
        .throwable())
    })
    .with_name(format!("{class}::helloAction"));
    classes
        .declare_class(Class::new(class).with_method(
            Method::new("helloAction", unbound).with_this(|_, _| {
                let response = Response::new(
                    Some(PhpString::from("Hello World!")),
                    200,
                    ResponseHeaderBag::empty(),
                )
                .map_err(|e| Arc::new(e) as Throwable)?;
                Ok(ControllerResult::Response(Handle::new(response)))
            }),
        ))
        .unwrap();
    Program::new(classes, Registry::default())
}

#[test]
fn testAnonymousMicroKernel() {
    let Some(project_dir) = framework_bundle_dir() else {
        return;
    };
    let file = format!("{project_dir}/Tests/Kernel/MicroKernelTraitTest.php");
    let class: &'static str =
        Box::leak(format!("{ANONYMOUS_KERNEL_PREFIX}{file}:149$0").into_boxed_str());
    let dir = TempDir::new("anonymous_kernel");
    program::declare(anonymous_kernel_program(class));
    let subclass = AnonymousKernel {
        class,
        file,
        project_dir,
        cache_dir: dir.0.clone(),
        classes: Arc::new(bootable_classes(&anonymous_kernel_classes(class))),
    };
    let kernel = kernel("test", subclass, &[]);

    let request: RequestHandle = Handle::new(Request::create("/").unwrap());
    let response = kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, false)
        .unwrap();

    assert_eq!(
        Some(PhpString::from("Hello World!")),
        response.with(|r| r.get_content().cloned())
    );
}

const FLEX_STYLE_KERNEL: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\FlexStyleMicroKernel";

/// `FlexStyleMicroKernel`: upstream's `flex-style/` directory as its
/// project, the trait's routes and two routes to `halloweenAction()`
/// (`[$this, 'halloweenAction']` and `$this->halloweenAction(...)`), the
/// `halloween` parameter, a `logger` and a `stdClass` service made by
/// `[$this, 'createHalloween']`.
struct FlexStyleMicroKernel {
    project_dir: String,
    cache_dir: String,
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for FlexStyleMicroKernel {
    fn class(&self) -> &'static str {
        FLEX_STYLE_KERNEL
    }

    fn file_name(&self) -> Option<String> {
        Some(format!("{}/src/FlexStyleMicroKernel.php", self.project_dir))
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(self.cache_dir.clone()))
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    /// `config/bundles.php`: `[FrameworkBundle::class => ['all' => true]]`.
    fn bundles_file(&self, path: &str) -> Option<PhpArray> {
        path.ends_with("/config/bundles.php").then(|| {
            php_array![
                "Symfony\\Bundle\\FrameworkBundle\\FrameworkBundle" => php_array!["all" => true],
            ]
        })
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }

    fn methods(&self) -> Vec<String> {
        vec!["createHalloween".to_owned()]
    }

    /// `createHalloween(LoggerInterface $logger, string $halloween)`: a
    /// `stdClass` with both.
    fn call_method(
        &self,
        _kernel: &MicroAppKernel<Self>,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("createHalloween") {
            return None;
        }
        let argument = |i: usize| arguments.get(i).cloned().unwrap_or_default();
        Some(Ok(StdClass::object(php_array![
            "logger" => argument(0),
            "halloween" => argument(1),
        ])))
    }

    fn configure_container(
        &self,
        kernel: &MicroAppKernel<Self>,
        c: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        c.parameters().set("halloween", "Have a great day!")?;

        let this = kernel.to_value()?;
        c.services()?
            .set(Some("logger"), Some("Psr\\Log\\NullLogger"))?
            .set(Some("stdClass"), Some("stdClass"))?
            .autowire(true)?
            .factory(php_array![this, "createHalloween"])?
            .arg("$halloween", "%halloween%")?;

        c.extension("framework", PhpArray::new(), false)?;
        Ok(())
    }

    fn configure_routes(
        &self,
        kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        php2rs_rustfony_framework_bundle::kernel::micro::configure_routes(self, kernel, routes)?;

        let this = kernel
            .to_value()
            .map_err(|e| symfony_config::Error::new(symfony_config::Class::Error, e.message()))?;
        let callable = Value::Array(php_array![this.clone(), "halloweenAction"]);
        routes.add("halloween", "/")?.controller(callable.clone())?;
        let halloween = program::current()
            .classes
            .controller(&callable)
            .ok_or_else(|| {
                symfony_config::Error::new(symfony_config::Class::Error, "no halloweenAction")
            })?;
        let closure = ClosureObject::new(
            "halloweenAction",
            Some(FLEX_STYLE_KERNEL.to_owned()),
            false,
            Vec::<String>::new(),
            halloween,
        )
        .with_this(this);
        routes
            .add("halloween2", "/h")?
            .controller(closure.object())?;
        Ok(())
    }
}

/// `class FlexStyleMicroKernel extends Kernel { use MicroKernelTrait; }`:
/// the members the container and the route loaders reflect.
fn flex_style_kernel_class() -> ClassMetadata {
    let mut easter = method("easterAction", None, vec![]);
    easter.attributes = vec![AttributeMetadata {
        class: "Symfony\\Component\\Routing\\Attribute\\Route".to_owned(),
        arguments: php_array!["/easter"],
    }];
    let mut class = ClassMetadata::class(FLEX_STYLE_KERNEL)
        .with_parent("Symfony\\Component\\HttpKernel\\Kernel")
        .with_method(method(
            "halloweenAction",
            None,
            vec![ParameterMetadata::new("o", Some("stdClass"))],
        ))
        .with_method(easter)
        .with_method(method(
            "createHalloween",
            None,
            vec![
                ParameterMetadata::new("logger", Some("Psr\\Log\\LoggerInterface")),
                ParameterMetadata::new("halloween", Some("string")),
            ],
        ));
    class.traits = vec!["Symfony\\Bundle\\FrameworkBundle\\Kernel\\MicroKernelTrait".to_owned()];
    class
}

/// `FlexStyleMicroKernel`'s program: `halloweenAction(\stdClass $o)` is
/// `new Response($o->halloween)`, `easterAction()` `new
/// Response('easter')`.
fn flex_style_kernel_program() -> Program {
    let unbound = |name: &str| {
        let message =
            format!("Non-static method {FLEX_STYLE_KERNEL}::{name}() cannot be called statically");
        Controller::new(move |_| {
            Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
        })
        .with_name(format!("{FLEX_STYLE_KERNEL}::{name}"))
    };
    let respond = |content: PhpString| {
        let response = Response::new(Some(content), 200, ResponseHeaderBag::empty())
            .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(ControllerResult::Response(Handle::new(response)))
    };
    let mut classes = HttpClassRegistry::new();
    classes
        .declare_class(
            Class::new(FLEX_STYLE_KERNEL)
                .with_method(
                    Method::new(
                        "halloweenAction",
                        unbound("halloweenAction").with_parameters([
                            symfony_http_kernel::controller::Parameter::new("o").typed("stdClass"),
                        ]),
                    )
                    .with_this(move |_, arguments| {
                        let halloween = arguments
                            .first()
                            .and_then(|o| match o {
                                Value::Object(o) => o.property(b"halloween"),
                                _ => None,
                            })
                            .and_then(|v| v.to_php_string())
                            .unwrap_or_default();
                        respond(halloween)
                    }),
                )
                .with_method(
                    Method::new("easterAction", unbound("easterAction"))
                        .with_this(move |_, _| respond(PhpString::from("easter"))),
                ),
        )
        .unwrap();
    Program::new(classes, Registry::default())
}

#[test]
fn testFlexStyle() {
    let Some(framework_bundle) = framework_bundle_dir() else {
        return;
    };
    let dir = TempDir::new("sf_flex_kernel");
    program::declare(flex_style_kernel_program());
    let subclass = FlexStyleMicroKernel {
        project_dir: format!("{framework_bundle}/Tests/Kernel/flex-style"),
        cache_dir: dir.0.clone(),
        classes: Arc::new(bootable_classes(&[flex_style_kernel_class()])),
    };
    let kernel = kernel("test", subclass, &[]);
    kernel.boot().unwrap();

    let content = |path: &str| {
        let request: RequestHandle = Handle::new(Request::create(path).unwrap());
        let response = kernel
            .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
            .unwrap();
        response.with(|r| r.get_content().cloned())
    };

    assert_eq!(Some(PhpString::from("Have a great day!")), content("/"));

    assert_eq!(Some(PhpString::from("Have a great day!")), content("/h"));

    assert_eq!(Some(PhpString::from("easter")), content("/easter"));
}

const KERNEL_COMMAND: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\KernelCommand";

/// `#[AsCommand(name: 'kernel:hello')] final class KernelCommand extends
/// MinimalKernel`: `__invoke(OutputInterface $output)` writes `Hello
/// Kernel!`.
struct KernelCommand {
    cache_dir: String,
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for KernelCommand {
    fn class(&self) -> &'static str {
        KERNEL_COMMAND
    }

    /// The cache directory stands for the project's (upstream's is the
    /// framework-bundle directory, which has no `config/`).
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(self.cache_dir.clone()))
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }

    /// `__invoke(OutputInterface $output): int`.
    fn execute(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _input: &mut symfony_console::input::input::Input,
        output: &mut dyn symfony_console::output::output::OutputInterface,
    ) -> Option<symfony_console::exception::Result<i64>> {
        Some(output.write("Hello Kernel!").map(|()| 0))
    }
}

/// `KernelCommand` with its attribute and `__invoke()`, and
/// `MinimalKernel`.
fn kernel_command_classes() -> Vec<ClassMetadata> {
    let mut command = ClassMetadata::class(KERNEL_COMMAND)
        .with_parent(MINIMAL_KERNEL)
        .with_method(method(
            "__invoke",
            Some("int"),
            vec![ParameterMetadata::new(
                "output",
                Some("Symfony\\Component\\Console\\Output\\OutputInterface"),
            )],
        ));
    command.attributes = vec![AttributeMetadata {
        class: "Symfony\\Component\\Console\\Attribute\\AsCommand".to_owned(),
        arguments: php_array!["name" => "kernel:hello"],
    }];
    let mut classes = simple_kernel_classes().to_vec();
    classes.truncate(1);
    classes.push(command);
    classes
}

#[test]
fn testKernelCommand() {
    let dir = TempDir::new("kernel_command");
    let subclass = KernelCommand {
        cache_dir: dir.0.clone(),
        classes: Arc::new(bootable_classes(&kernel_command_classes())),
    };
    let kernel = kernel("test", subclass, &[]);
    let mut application = php2rs_rustfony_framework_bundle::console::Application::new(
        kernel as Arc<dyn symfony_http_kernel::kernel::KernelInterface>,
    )
    .unwrap();

    let mut input =
        symfony_console::input::input::Input::array(php_array!["command" => "kernel:hello"], None)
            .unwrap();
    let mut output = symfony_console::output::output::BufferedOutput::new(None, false, None);

    assert!(application.has("kernel:hello").unwrap());
    assert_eq!(0, application.do_run(&mut input, &mut output).unwrap());
    assert_eq!("Hello Kernel!", output.fetch());
}

const DEBUG_WARMUP_KERNEL: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\DebugWarmupKernel";

/// `DebugWarmupKernel`: a debug kernel (`parent::__construct('test',
/// true)`) with its cache and log directory, the `framework` extension
/// (`http_method_override: false`, `handle_all_throwables: true`), a
/// `logger`, and no routes.
struct DebugWarmupKernel {
    cache_dir: String,
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for DebugWarmupKernel {
    fn class(&self) -> &'static str {
        DEBUG_WARMUP_KERNEL
    }

    /// The temporary directory stands for the project's (upstream's is
    /// the framework-bundle directory, which has no `config/`).
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(std::env::temp_dir().to_string_lossy().replace('\\', "/"))
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(self.cache_dir.clone()))
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        c: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        c.extension(
            "framework",
            php_array!["http_method_override" => false, "handle_all_throwables" => true],
            false,
        )?;
        c.services()?
            .set(Some("logger"), Some("Psr\\Log\\NullLogger"))?;
        Ok(())
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _routes: &RoutingConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        Ok(())
    }
}

#[test]
fn testRebootDumpsDebugContainerInWarmupDir() {
    let dir = TempDir::new("sf_debug_warmup_");
    let cache_dir = format!("{}/cache", dir.0);
    let warmup_dir = format!("{cache_dir}_warmup");

    let mut class = ClassMetadata::class(DEBUG_WARMUP_KERNEL)
        .with_parent("Symfony\\Component\\HttpKernel\\Kernel");
    class.traits = vec!["Symfony\\Bundle\\FrameworkBundle\\Kernel\\MicroKernelTrait".to_owned()];
    let subclass = DebugWarmupKernel {
        cache_dir,
        classes: Arc::new(bootable_classes(&[class])),
    };
    let kernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(MicroKernel::new(subclass)),
        globals(&[]),
    )
    .unwrap();

    kernel.boot().unwrap();
    let container_class = kernel
        .get_container()
        .unwrap()
        .get_parameter("kernel.container_class")
        .unwrap();

    symfony_http_kernel::kernel::RebootableInterface::reboot(&*kernel, Some(&warmup_dir)).unwrap();

    assert_eq!(
        std::fs::canonicalize(&warmup_dir).ok(),
        kernel
            .get_container()
            .unwrap()
            .get_parameter("kernel.build_dir")
            .unwrap()
            .to_php_string()
            .and_then(|dir| std::fs::canonicalize(dir.to_string_lossy().as_ref()).ok())
    );
    let xml = format!(
        "{warmup_dir}/{}.xml",
        container_class.to_php_string().unwrap().to_string_lossy()
    );
    assert!(std::path::Path::new(&xml).is_file(), "{xml}");
}
