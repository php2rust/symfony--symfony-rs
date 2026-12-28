//! Port of Symfony\Bundle\WebProfilerBundle\Tests\DependencyInjection\WebProfilerExtensionTest.php.
//!
//! The container of `setUp()` is a `ContainerBuilder` whose class registry
//! has the constructors of the services it creates: the bundle's
//! ([`symfony_web_profiler_bundle::services`]), the HTTP kernel's
//! (`Profiler`, `HtmlErrorRenderer`), the event dispatcher's and Twig's,
//! and the test's own classes (`Router`, `NullProfilerStorage`, the
//! kernel stub, `ArrayLoader`, `DumpDataCollector`).
//!
//! Upstream: symfony/web-profiler-bundle Tests/DependencyInjection/WebProfilerExtensionTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};
use symfony_event_dispatcher::dependency_injection::RegisterListenersPass;
use symfony_http_kernel::data_collector::DumpDataCollector;
use symfony_http_kernel::data_collector::dump_data_collector::FileLinkFormat;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::ProfileRef;
use symfony_http_kernel::profiler::collector::collector;
use symfony_http_kernel::profiler::profiler_storage_interface::{Find, ProfilerStorageInterface};
use symfony_http_kernel::profiler::services::{COLLECTOR, ProfilerStorageObject, collector_value};
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::RequestContextObject;
use symfony_routing::route_collection::{RouteCollection, RouteCollectionObject};
use symfony_twig_bridge::service::{ARRAY_LOADER, ArrayLoaderObject};
use symfony_web_profiler_bundle::dependency_injection::WebProfilerExtension;

const ROUTER: &str = "Symfony\\Bundle\\WebProfilerBundle\\Tests\\DependencyInjection\\Router";
const NULL_PROFILER_STORAGE: &str =
    "Symfony\\Bundle\\WebProfilerBundle\\Tests\\DependencyInjection\\NullProfilerStorage";
const DUMP_DATA_COLLECTOR: &str =
    "Symfony\\Component\\HttpKernel\\DataCollector\\DumpDataCollector";
const HTML_ERROR_RENDERER: &str =
    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer";
const EVENT_DISPATCHER: &str = "Symfony\\Component\\EventDispatcher\\EventDispatcher";
const ENVIRONMENT: &str = "Twig\\Environment";
const PROFILER: &str = "Symfony\\Component\\HttpKernel\\Profiler\\Profiler";
const KERNEL_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\KernelInterface";

/// `class Router implements RouterInterface`: `generate()` returns
/// nothing (a `TypeError` for its `string` return type).
#[derive(Debug, Default)]
struct Router {
    context: std::sync::Mutex<Option<Value>>,
}

impl PhpObject for Router {
    fn class(&self) -> &'static str {
        ROUTER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            ROUTER,
            "Symfony\\Component\\Routing\\RouterInterface",
            "Symfony\\Component\\Routing\\Matcher\\UrlMatcherInterface",
            "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface",
            "Symfony\\Component\\Routing\\RequestContextAwareInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        [
            "setContext",
            "getContext",
            "getRouteCollection",
            "generate",
            "match",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "setcontext" => {
                *self.context.lock().unwrap() = arguments.first().cloned();
                Ok(Value::Null)
            }
            "getcontext" => Ok(self
                .context
                .lock()
                .unwrap()
                .clone()
                .unwrap_or_else(|| RequestContextObject::value(RequestContext::default()))),
            "getroutecollection" => {
                Ok(RouteCollectionObject::new(RouteCollection::new()).to_value())
            }
            "generate" => Err(Thrown::new(
                "TypeError",
                PhpString::from(format!(
                    "{ROUTER}::generate(): Return value must be of type string, none returned"
                )),
                0,
            )),
            "match" => Ok(Value::Array(PhpArray::new())),
            _ => return None,
        })
    }
}

/// `class NullProfilerStorage implements ProfilerStorageInterface`.
#[derive(Debug)]
struct NullProfilerStorage;

impl ProfilerStorageInterface for NullProfilerStorage {
    fn class(&self) -> &str {
        NULL_PROFILER_STORAGE
    }

    fn find(&self, _criteria: &Find<'_>) -> Result<Vec<PhpArray>, Throwable> {
        Ok(Vec::new())
    }

    fn read(&self, _token: &str) -> Result<Option<ProfileRef>, Throwable> {
        Ok(None)
    }

    fn write(&self, _profile: &ProfileRef) -> Result<bool, Throwable> {
        Ok(true)
    }

    fn purge(&self) {}
}

/// `$this->createStub(KernelInterface::class)`.
#[derive(Debug)]
struct KernelStub;

impl PhpObject for KernelStub {
    fn class(&self) -> &'static str {
        "KernelInterface_Stub"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(KERNEL_INTERFACE)
    }
}

/// The classes the container creates.
fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    symfony_http_kernel::services::register_classes(&mut registry);
    symfony_http_kernel::profiler::services::register_classes(&mut registry);
    symfony_event_dispatcher::dependency_injection::register_classes(&mut registry);
    symfony_twig_bundle::services::register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    symfony_dependency_injection::closure::register_classes(&mut registry);
    symfony_web_profiler_bundle::services::register_classes(&mut registry);
    registry.add_class(
        ClassMetadata::class(ROUTER).with_constructor(|_| Ok(Value::new_object(Router::default()))),
    );
    registry.add_class(
        ClassMetadata::class(NULL_PROFILER_STORAGE).with_constructor(|_| {
            Ok(Value::new_object(ProfilerStorageObject(Arc::new(
                NullProfilerStorage,
            ))))
        }),
    );
    registry.add_class(
        ClassMetadata::class(ARRAY_LOADER).with_constructor(|_| Ok(ArrayLoaderObject::value(&[]))),
    );
    registry.add_class(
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
    Arc::new(registry)
}

/// `setUp()`.
fn set_up() -> ContainerBuilder {
    // the deprecation messages of the configuration name the version
    symfony_config::composer::set_installed_versions([(
        "symfony/web-profiler-bundle",
        Some("8.1.9.0"),
    )]);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
        .register("data_collector.dump", Some(DUMP_DATA_COLLECTOR))
        .unwrap()
        .set_public(true);
    container
        .register(
            "error_handler.error_renderer.html",
            Some(HTML_ERROR_RENDERER),
        )
        .unwrap()
        .set_public(true);
    container
        .register("event_dispatcher", Some(EVENT_DISPATCHER))
        .unwrap()
        .set_public(true);
    container
        .register("router", Some(ROUTER))
        .unwrap()
        .set_public(true);
    container
        .register("twig", Some(ENVIRONMENT))
        .unwrap()
        .set_public(true);
    container
        .register("twig_loader", Some(ARRAY_LOADER))
        .unwrap()
        .add_argument(Value::Array(PhpArray::new()))
        .set_public(true);
    container
        .register("twig", Some(ENVIRONMENT))
        .unwrap()
        .add_argument(Reference::new("twig_loader"))
        .set_public(true);
    container
        .set_parameter("kernel.bundles", Value::Array(PhpArray::new()))
        .unwrap();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");
    container.set_parameter("kernel.cache_dir", dir).unwrap();
    container.set_parameter("kernel.build_dir", dir).unwrap();
    container.set_parameter("kernel.debug", false).unwrap();
    container.set_parameter("kernel.project_dir", dir).unwrap();
    container.set_parameter("kernel.charset", "UTF-8").unwrap();
    container
        .set_parameter("debug.file_link_format", Value::Null)
        .unwrap();
    container
        .set_parameter(
            "profiler.class",
            Value::Array(PhpArray::list([Value::from(PROFILER)])),
        )
        .unwrap();
    container
        .register("profiler", Some(PROFILER))
        .unwrap()
        .set_public(true)
        .add_argument(Definition::new(
            Some(NULL_PROFILER_STORAGE),
            PhpArray::new(),
        ));
    container
        .set_parameter("data_collector.templates", Value::Array(PhpArray::new()))
        .unwrap();
    container
        .set("kernel", Some(Value::new_object(KernelStub)))
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(RegisterListenersPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container
}

/// `assertSaneContainer($container)`: every service that was not removed
/// can be created.
fn assert_sane_container(container: &Shared) {
    let mut container = container.lock().unwrap();
    let removed = container.get_removed_ids().clone();
    let mut errors = Vec::new();
    for id in container.get_service_ids() {
        if removed.contains_key(id.as_str()) {
            continue;
        }
        if let Err(error) = container.get(&id, InvalidBehavior::Exception) {
            errors.push((id, error.to_string()));
        }
    }
    assert_eq!(Vec::<(String, String)>::new(), errors);
}

/// A compiled container, shared: its closures and iterators resolve
/// through it.
type Shared = Arc<Mutex<ContainerBuilder>>;

/// `getCompiledContainer()`.
fn compiled_container(mut container: ContainerBuilder) -> Shared {
    if container.has("web_profiler.debug_toolbar") {
        container
            .get_definition("web_profiler.debug_toolbar")
            .unwrap()
            .set_public(true);
    }
    container.compile(false).unwrap();
    container
        .set("kernel", Some(Value::new_object(KernelStub)))
        .unwrap();
    let shared = Arc::new(Mutex::new(container));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    shared
}

/// `$extension->load($configs, $this->container)` and
/// `removeDefinition('web_profiler.controller.exception')`.
fn load(container: &mut ContainerBuilder, config: PhpArray) {
    WebProfilerExtension::new()
        .load(&[config.into()], container)
        .unwrap();
    container.remove_definition("web_profiler.controller.exception");
}

/// `isEnabled()` of the compiled `web_profiler.debug_toolbar`.
fn is_listener_enabled(container: &Shared) -> bool {
    let listener = container
        .lock()
        .unwrap()
        .get("web_profiler.debug_toolbar", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    listener
        .as_object()
        .unwrap()
        .call_method("isEnabled", &[])
        .unwrap()
        .unwrap()
        .is_truthy()
}

#[rstest]
#[case::debug_false(false)]
#[case::debug_true(true)]
fn testDefaultConfig(#[case] debug: bool) {
    let mut container = set_up();
    container.set_parameter("kernel.debug", debug).unwrap();

    load(&mut container, PhpArray::new());

    assert!(!container.has("web_profiler.debug_toolbar"));
    assert_eq!(
        php_array![php_array!["method" => "reset"]],
        container
            .get_definition("twig.extension.webprofiler")
            .unwrap()
            .tag("kernel.reset")
    );

    assert_sane_container(&compiled_container(container));
}

#[rstest]
#[case::disabled(false, false, false)]
#[case::enabled(true, true, true)]
fn testToolbarConfig(
    #[case] toolbar_enabled: bool,
    #[case] listener_injected: bool,
    #[case] listener_enabled: bool,
) {
    let mut container = set_up();
    load(&mut container, php_array!["toolbar" => toolbar_enabled]);

    assert_eq!(
        listener_injected,
        container.has("web_profiler.debug_toolbar")
    );

    let container = compiled_container(container);
    assert_sane_container(&container);

    if listener_injected {
        assert_eq!(listener_enabled, is_listener_enabled(&container));
    }
}

#[rstest]
#[case::intercept_only(false, true, true, false)]
#[case::neither(false, false, false, false)]
#[case::both(true, true, true, true)]
fn testToolbarConfigUsingInterceptRedirects(
    #[case] toolbar_enabled: bool,
    #[case] intercept_redirects: bool,
    #[case] listener_injected: bool,
    #[case] listener_enabled: bool,
) {
    let mut container = set_up();
    load(
        &mut container,
        php_array![
            "toolbar" => toolbar_enabled,
            "intercept_redirects" => intercept_redirects,
        ],
    );

    assert_eq!(
        listener_injected,
        container.has("web_profiler.debug_toolbar")
    );

    let container = compiled_container(container);
    assert_sane_container(&container);

    if listener_injected {
        assert_eq!(listener_enabled, is_listener_enabled(&container));
    }
}

#[test]
fn testToolbarListenerDoesNotBuildTwig() {
    let mut container = set_up();
    load(&mut container, php_array!["toolbar" => true]);

    let container = compiled_container(container);
    let mut container = container.lock().unwrap();
    container
        .get("web_profiler.debug_toolbar", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();

    assert!(!container.initialized("twig"));
}
