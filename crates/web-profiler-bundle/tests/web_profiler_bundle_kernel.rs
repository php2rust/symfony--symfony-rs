//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Functional\WebProfilerBundleKernel.php:
//! a `MicroKernelTrait` kernel with `FrameworkBundle`, `TwigBundle` and
//! `WebProfilerBundle`, the profiler's and the toolbar's routes, and a
//! homepage controller.
//!
//! The kernel boots on the class registry PHP's autoloader gave when it
//! ran the tests (`data/functional.json`, `scripts/record.sh
//! web-profiler-bundle-functional-kernel`), with the Rust constructors of
//! the run-time classes. The bundle's routing files are imported from its
//! embedded directory (`vendor://symfony/web-profiler-bundle`, PHP's
//! `__DIR__.'/../..'`). `sys_get_temp_dir()` is a directory of its own for
//! each kernel (`ROOT/tmp`), with the bundle's root (`ROOT/bundle`, its
//! `composer.json`) and the packages' resource directories the extensions
//! read (`ROOT/vendor`), removed when the kernel is dropped; a kernel's
//! `spl_object_id()` is its number in this process.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Functional/WebProfilerBundleKernel.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, PhpString, Value, php_array};
use serde_json::Value as Json;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{BundleClasses, BundleInterface};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::recorded_classes;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_http_foundation::exception::Error as HttpError;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry as HttpClassRegistry, Method};
use symfony_http_kernel::data_collector::DumpDataCollector;
use symfony_http_kernel::data_collector::dump_data_collector::FileLinkFormat;
use symfony_http_kernel::data_collector::request_data_collector::{
    ClosureSource, Source, SourceReflector, set_source_reflector,
};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::profiler::collector::collector;
use symfony_http_kernel::profiler::services::{COLLECTOR, collector_value};
use symfony_http_kernel::program::{self, Program};
use symfony_routing::loader::configurator::{AddTrait as _, RouteTrait as _, RoutingConfigurator};
use symfony_twig_bundle::TwigBundle;
use symfony_web_profiler_bundle::WebProfilerBundle;

/// What PHP gave (`data/functional.json`).
pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional.json")).expect("the recording")
});

/// `WebProfilerBundleKernel::class`.
pub const CLASS: &str =
    "Symfony\\Bundle\\WebProfilerBundle\\Tests\\Functional\\WebProfilerBundleKernel";

const DUMP_DATA_COLLECTOR: &str =
    "Symfony\\Component\\HttpKernel\\DataCollector\\DumpDataCollector";

/// The embedded routing files (`__DIR__.'/../../Resources/config/routing'`).
const ROUTING: &str = "vendor://symfony/web-profiler-bundle/Resources/config/routing";

/// Serializes the kernels that set the recorded install's versions.
static INSTALL: Mutex<()> = Mutex::new(());

/// The kernels made in this process: `spl_object_id()`.
static IDS: AtomicUsize = AtomicUsize::new(0);

/// The recorded PHP's loaded extensions.
fn platform() -> Platform {
    Platform {
        extensions: DATA["extensions"]
            .as_array()
            .expect("extensions")
            .iter()
            .filter_map(|e| e.as_str().map(str::to_owned))
            .collect(),
    }
}

/// The classes PHP declared, with the Rust constructors of the run-time
/// classes.
fn classes(root: &str) -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], root);
    let run_time_classes = symfony_framework_bundle::run_time_classes();
    registry.adopt_implementations(&run_time_classes);
    symfony_bundle_test::declare_later_classes(&mut registry, &run_time_classes);
    let mut bundles = ClassRegistry::new();
    symfony_twig_bundle::register_classes(&mut bundles);
    symfony_twig_bundle::services::register_classes(&mut bundles);
    symfony_twig_bundle::bridge_services::register_classes(&mut bundles);
    symfony_web_profiler_bundle::services::register_classes(&mut bundles);
    registry.adopt_implementations(&bundles);
    // Twig makes its escaper runtime at the first render, after PHP's
    // recording of the declared classes.
    if let Some(escaper) = bundles.class("Twig\\Runtime\\EscaperRuntime") {
        registry.add_implementation((*escaper).clone());
    }
    symfony_dependency_injection::env_var_classes::register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    symfony_dependency_injection::closure::register_classes(&mut registry);
    // `$container->register('data_collector.dump', DumpDataCollector::class)`.
    registry.add_implementation(
        ClassMetadata::class(DUMP_DATA_COLLECTOR).with_constructor(|_| {
            Ok(collector_value(
                DUMP_DATA_COLLECTOR,
                collector(Box::new(DumpDataCollector::new(
                    None,
                    FileLinkFormat::None,
                    None,
                    None,
                    None,
                    None,
                ))),
                COLLECTOR,
                Vec::new(),
                None,
            ))
        }),
    );
    registry
}

const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";

const NO_HEADERS: [(&str, PhpString); 0] = [];

/// A public method of the kernel that gives a response.
fn action(
    name: &str,
    parameters: Vec<Parameter>,
    body: impl Fn(&[Value]) -> Result<Response, HttpError> + Send + Sync + 'static,
) -> Method {
    let full_name = format!("{CLASS}::{name}");
    let message = format!("Non-static method {full_name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&full_name)
    .with_parameters(parameters);
    Method::new(name, unbound).with_this(move |_, arguments| {
        let response = body(arguments).map_err(|e| Arc::new(e) as Throwable)?;
        Ok(ControllerResult::Response(Handle::new(response)))
    })
}

/// The program the controllers are: the kernel's controllers and the
/// bundle's.
fn program() -> Program {
    let mut classes = HttpClassRegistry::new();
    classes
        .declare_class(
            Class::new(CLASS)
                .with_method(action("homepageController", Vec::new(), |_| {
                    let content = "<html><head></head><body>Homepage Controller.</body></html>";
                    Response::new(Some(content), 200, ResponseHeaderBag::empty())
                }))
                .with_method(action(
                    "redirectController",
                    vec![Parameter::new("request").typed(REQUEST)],
                    |arguments| {
                        let request = arguments.first().and_then(as_request).expect("a request");
                        let location = request.with(|r| r.query().get_string("location", ""))?;
                        RedirectResponse::new(location, 302, NO_HEADERS).map(Response::from)
                    },
                ))
                .with_method(action("cspController", Vec::new(), |_| {
                    let content = "<html><head></head><body>CSP Controller.</body></html>";
                    let csp = PhpString::from("default-src 'self'");
                    let headers = ResponseHeaderBag::new([("Content-Security-Policy", csp)])?;
                    Response::new(Some(content), 200, headers)
                })),
        )
        .expect("the kernel's class");
    symfony_web_profiler_bundle::controller::classes::declare_classes(&mut classes)
        .expect("the controllers' classes");
    Program::new(classes, Registry::default())
}

/// What reflection gives the request collector of the controllers: the
/// kernel's `homepageController()` in the kernel's file (at the line of
/// upstream's), and no file for the others (as for PHP's internal
/// functions).
struct KernelReflector {
    /// The kernel's file.
    file: String,
}

impl SourceReflector for KernelReflector {
    fn method(&self, class: &str, method: &str) -> Option<Source> {
        if class.eq_ignore_ascii_case(CLASS) && method.eq_ignore_ascii_case("homepageController") {
            return Some(Source {
                file: Value::from(self.file.as_str()),
                line: Value::Int(89),
            });
        }
        Some(self.class(class))
    }

    fn is_callable(&self, _class: &str, _method: &str, _on_object: bool) -> bool {
        false
    }

    fn class(&self, _class: &str) -> Source {
        Source {
            file: Value::Bool(false),
            line: Value::Bool(false),
        }
    }

    fn closure(&self, _name: &str) -> ClosureSource {
        ClosureSource {
            source: self.class(""),
            anonymous: true,
            called_class: None,
        }
    }
}

/// `class WebProfilerBundleKernel extends Kernel { use MicroKernelTrait; }`.
pub struct WebProfilerBundleKernel {
    /// `ROOT`.
    root: String,
    /// `spl_object_id($this)`.
    id: usize,
    /// `$interceptRedirects`.
    intercept_redirects: bool,
    classes: Arc<ClassRegistry>,
}

impl WebProfilerBundleKernel {
    /// `new WebProfilerBundleKernel($interceptRedirects)`:
    /// `parent::__construct('test', false)`.
    pub fn create(intercept_redirects: bool) -> Arc<MicroAppKernel<Self>> {
        let id = IDS.fetch_add(1, Ordering::SeqCst) + 1;
        let root = std::env::temp_dir()
            .join(format!(
                "web-profiler-functional-{}-{id}",
                std::process::id()
            ))
            .to_string_lossy()
            .replace('\\', "/");
        let _ = std::fs::remove_dir_all(&root);
        for dir in [
            "tmp",
            "bundle",
            // The translations directories of the installed packages,
            // which FrameworkBundle gives the translator, and
            // twig-bridge's form themes, which TwigBundle adds to the
            // loader.
            "vendor/symfony/twig-bridge/Resources/views/Form",
            "vendor/symfony/validator/Resources/translations",
            "vendor/symfony/form/Resources/translations",
            "vendor/symfony/security-core/Resources/translations",
        ] {
            std::fs::create_dir_all(format!("{root}/{dir}")).expect("a directory");
        }
        // The bundle's root: Kernel::getProjectDir() finds its composer.json.
        std::fs::write(format!("{root}/bundle/composer.json"), "{}\n").expect("composer.json");
        {
            let _guard = INSTALL.lock().unwrap_or_else(PoisonError::into_inner);
            let versions = recorded_classes::installed_versions(&DATA["versions"]);
            symfony_config::composer::set_installed_versions(
                versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())),
            );
            // The packages only the root's require-dev reaches, which
            // `willBeAvailable()` leaves out (symfony/console for
            // TwigBundle's commands).
            let dev: Vec<&str> = DATA["versions"]
                .as_object()
                .expect("versions")
                .iter()
                .filter(|(_, v)| v["dev_requirement"].as_bool() == Some(true))
                .map(|(name, _)| name.as_str())
                .collect();
            symfony_config::composer::set_dev_requirements(dev);
            symfony_config::composer::set_root_package("symfony/web-profiler-bundle");
        }
        program::declare(program());
        set_source_reflector(Some(Arc::new(KernelReflector {
            file: format!("{root}/bundle/Tests/Functional/WebProfilerBundleKernel.php"),
        })));
        let subclass = Self {
            classes: Arc::new(classes(&root)),
            root,
            id,
            intercept_redirects,
        };
        Kernel::create("test", false, MicroKernel::new(subclass)).expect("the kernel")
    }

    /// `sys_get_temp_dir()`.
    fn tmp(&self) -> String {
        format!("{}/tmp", self.root)
    }
}

impl Drop for WebProfilerBundleKernel {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl MicroKernelSubclass for WebProfilerBundleKernel {
    fn class(&self) -> &str {
        CLASS
    }

    fn file_name(&self) -> Option<String> {
        Some(format!(
            "{}/bundle/Tests/Functional/WebProfilerBundleKernel.php",
            self.root
        ))
    }

    fn platform(&self) -> Platform {
        platform()
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/bundle", self.root))
    }

    /// `sys_get_temp_dir().'/cache-'.spl_object_id($this)`, and
    /// `'-intercept'` for a kernel that intercepts redirects (upstream's
    /// directory of the bundle is the kernel's own `tmp` here).
    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        let suffix = if self.intercept_redirects {
            "-intercept"
        } else {
            ""
        };
        Ok(format!("{}/cache-{}{suffix}", self.tmp(), self.id))
    }

    /// `sys_get_temp_dir().'/log-'.spl_object_id($this)`.
    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log-{}", self.tmp(), self.id)))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(platform())),
            Arc::new(TwigBundle::new()),
            Arc::new(WebProfilerBundle::new()),
        ])
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        routes
            .import(format!("{ROUTING}/profiler.php"), None, false, &Value::Null)?
            .prefix("/_profiler", true)?;
        routes
            .import(format!("{ROUTING}/wdt.php"), None, false, &Value::Null)?
            .prefix("/_wdt", true)?;
        routes
            .add("_", "/")?
            .controller("kernel::homepageController")?;
        routes
            .add("redirect", "/redirect")?
            .controller("kernel::redirectController")?;
        routes
            .add("csp", "/csp")?
            .controller("kernel::cspController")?;
        Ok(())
    }

    /// `configureContainer(ContainerBuilder $container, LoaderInterface
    /// $loader)`.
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
        let mut container = builder.lock().unwrap_or_else(PoisonError::into_inner);
        container.load_from_extension(
            "framework",
            Some(php_array! {
                "secret" => "foo-secret",
                "profiler" => php_array! { "only_exceptions" => false },
                "session" => php_array! {
                    "handler_id" => Value::Null,
                    "storage_factory_id" => "session.storage.factory.mock_file",
                    "cookie-secure" => "auto",
                    "cookie-samesite" => "lax",
                },
                "router" => php_array! { "utf8" => true },
            }),
        )?;
        container.load_from_extension(
            "web_profiler",
            Some(php_array! {
                "toolbar" => true,
                "intercept_redirects" => self.intercept_redirects,
            }),
        )?;
        Ok(())
    }

    fn build(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        container.register("data_collector.dump", Some(DUMP_DATA_COLLECTOR))?;
        container.register("logger", Some("Psr\\Log\\NullLogger"))?;
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(Arc::clone(&self.classes))
    }
}
