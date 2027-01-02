//! Port of Tests/HttpClientBundleTest.php.
//!
//! `HttpClient::create()` gives a `NativeHttpClient` here, so the shutdown
//! test makes the transport a `CurlHttpClient`, as PHP's `create()` does
//! with the curl extension.
//!
//! Upstream: symfony/http-client Tests/HttpClientBundleTest.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_http_client::bundle::HttpClientBundle;
use php2rs_rustfony_http_client::data_collector::http_client_data_collector::HttpClientDataCollector;
use php2rs_rustfony_http_client::dependency_injection::register_classes;
use php2rs_rustfony_http_client::dependency_injection::services::{
    HTTP_CLIENT, HTTP_CLIENT_INTERFACE, HttpClientObject, SharedClient, mock_response_value,
};
use php2rs_rustfony_http_client::{CurlHttpClient, HttpClientInterface as _, MockResponse};
use rstest::rstest;
use symfony_bundle_test::{
    TestKernel, VarDir, assert_instance_of, get, load, public_aliases, reference_id,
    registry as bundle_registry,
};
use symfony_cache::dependency_injection::register_classes as register_cache_classes;
use symfony_dependency_injection::attribute::TARGET;
use symfony_dependency_injection::bundle_support::service::{Service, argument};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, MergeExtensionConfigurationPass, Pass, PassType,
    RemoveMissingDependenciesPass,
};
use symfony_dependency_injection::container_builder::GlobalsEnvVarResolver;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::{BundleInterface as _, KernelInterface as _};
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::{ContainerBuilder, Result, logger_object};
use symfony_http_kernel::profiler::services::collector_of;

use crate::http_client_test_case::set_up;

const MOCK_FACTORY: &str = "Symfony\\Component\\HttpClient\\Tests\\MockResponseFactory";
const AUTOWIRED_CLIENT: &str = "Symfony\\Component\\HttpClient\\Tests\\AutowiredScopedClient";
const CLIENT_HOLDER: &str = "Symfony\\Component\\HttpClient\\Tests\\SelfReferencingClientHolder";
const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const CURL_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\CurlHttpClient";
const RECORDER_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\RecorderHttpClient";

fn guard<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The client of an `AutowiredScopedClient` or a
/// `SelfReferencingClientHolder`.
struct ClientHolder {
    client: SharedClient,
    /// `$this->self = $this`: the object is in a reference cycle.
    this: Mutex<Value>,
}

/// The classes of the test's kernels.
fn classes(registry: &mut ClassRegistry) {
    register_cache_classes(registry);
    logger_object::register_classes(registry);
    register_classes(registry);

    registry.add_class(ClassMetadata::class(MOCK_FACTORY).with_constructor(|_| {
        Ok(Service::new(MOCK_FACTORY, ())
            .with_methods(&["__invoke"], |(), _, _| {
                Some(Ok(mock_response_value("{\"foo\":\"bar\"}")))
            })
            .into_value())
    }));

    let mut client = ParameterMetadata::new("client", Some(HTTP_CLIENT_INTERFACE));
    client.attributes.push(AttributeMetadata {
        class: TARGET.to_owned(),
        arguments: php_array!["scoped_client"],
    });
    registry.add_class(
        ClassMetadata::class(AUTOWIRED_CLIENT)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![client]))
            .with_constructor(|arguments| Ok(holder(AUTOWIRED_CLIENT, arguments))),
    );
    registry.add_class(
        ClassMetadata::class(CLIENT_HOLDER).with_constructor(|arguments| {
            let value = holder(CLIENT_HOLDER, arguments);
            if let Some(holder) = Service::<ClientHolder>::of(&value) {
                *guard(&holder.this) = value.clone();
            }
            Ok(value)
        }),
    );
}

/// `new $class($client)`.
fn holder(class: &str, arguments: &PhpArray) -> Value {
    let client = HttpClientObject::of(&argument(arguments, 0, "client")).expect("a client");
    Service::new(
        class,
        ClientHolder {
            client,
            this: Mutex::default(),
        },
    )
    .into_value()
}

fn client(kernel: &Kernel, id: &str) -> SharedClient {
    HttpClientObject::of(&get(kernel, id)).expect("a client")
}

type Kernel = Arc<symfony_dependency_injection::kernel::AbstractKernel<TestKernel>>;

/// `new TestHttpClientKernel($env, $debug, $this->varDir)`, booted.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the arguments of the test's kernel"
)]
fn kernel(profiler: bool, debug: bool) -> Kernel {
    let kernel = TestKernel::new(
        "Symfony\\Component\\HttpClient\\Tests\\TestHttpClientKernel",
        &bundle_registry(classes),
        || [Arc::new(HttpClientBundle::bundle()) as _],
    )
    .with_configuration(move |container| {
        container.extension(
            "http_client",
            php_array![
                "mock_response_factory" => "test.mock_factory",
                "scoped_clients" => php_array![
                    "scoped_client" => php_array![
                        "base_uri" => "https://example.com/",
                        "headers" => php_array!["X-Scoped" => "yes"],
                    ],
                    "cached_client" => php_array![
                        "base_uri" => "https://example.com/",
                        "caching" => php_array!["cache_pool" => "test.cache_pool"],
                    ],
                ],
            ],
            false,
        )?;

        let services = container.services()?;
        services.set(Some("test.mock_factory"), Some(MOCK_FACTORY))?;
        services.set(Some("test.cache_pool"), Some(ARRAY_ADAPTER))?;
        services.set(Some("logger"), Some(logger_object::NULL_LOGGER))?;
        services
            .set(Some("test.autowired_scoped_client"), Some(AUTOWIRED_CLIENT))?
            .autowire(true)?
            .public()?;
        public_aliases(
            container,
            &[
                ("test.client", "http_client"),
                ("test.scoped_client", "scoped_client"),
                ("test.cached_client", "cached_client"),
            ],
        )?;

        if profiler {
            // the data collector is kept only when a profiler collects it
            services.set(Some("profiler"), Some("stdClass"))?;
            public_aliases(
                container,
                &[("test.data_collector", "data_collector.http_client")],
            )?;
        }
        Ok(())
    });
    if debug {
        kernel.boot()
    } else {
        kernel.without_debug().boot()
    }
}

#[test]
fn testTheDefaultClientIsRegistered() {
    let kernel = kernel(false, false);

    assert_instance_of(HTTP_CLIENT_INTERFACE, &get(&kernel, "test.client"));
    let content = client(&kernel, "test.client")
        .request("GET", b"https://example.com/", PhpArray::new())
        .unwrap()
        .get_content(true)
        .unwrap();

    assert_eq!(b"{\"foo\":\"bar\"}", content.as_bytes());
}

#[test]
fn testScopedClientsAreRegistered() {
    let kernel = kernel(false, false);

    let scoped = client(&kernel, "test.scoped_client");
    let response = scoped.request("GET", b"/path", PhpArray::new()).unwrap();
    assert_eq!(
        Value::from("https://example.com/path"),
        response.get_info(Some("url"))
    );
    let mock = response
        .into_any()
        .downcast::<MockResponse>()
        .expect("a MockResponse");
    let options = mock.get_request_options();
    let headers = options.get(&Key::from("headers")).unwrap();
    assert!(
        headers
            .as_array()
            .unwrap()
            .values()
            .any(|header| *header == Value::from("X-Scoped: yes")),
        "{headers:?}"
    );

    let autowired = get(&kernel, "test.autowired_scoped_client");
    let autowired = Service::<ClientHolder>::of(&autowired).unwrap();
    assert!(Arc::ptr_eq(&scoped.0, &autowired.client.0));
}

#[rstest]
#[case::debug(true)]
#[case::profiler(false)]
fn testTheClientsAreTracedWhenTheProfilerIsEnabled(#[case] debug: bool) {
    let kernel = kernel(true, debug);

    let collector = collector_of(&get(&kernel, "test.data_collector")).unwrap();
    client(&kernel, "test.client")
        .request("GET", b"https://example.com/", PhpArray::new())
        .unwrap()
        .get_content(true)
        .unwrap();
    let mut collector = guard(&collector);
    collector.late_collect();

    let collector = collector
        .as_any()
        .downcast_ref::<HttpClientDataCollector>()
        .unwrap();
    assert_eq!(1, collector.get_request_count());
    assert_eq!(
        ["http_client", "scoped_client", "cached_client"].map(Key::from),
        collector.get_clients().keys().cloned().collect::<Vec<_>>()[..]
    );
}

/// The compiler pass of `TestTracedClientsCompilerPassKernel`.
struct TracedClients(Arc<Mutex<Vec<String>>>);

impl CompilerPassInterface for TracedClients {
    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface@anonymous"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let calls = container
            .get_definition("data_collector.http_client")?
            .method_calls();
        for call in calls.values() {
            let arguments = call.as_array().unwrap().get(&Key::Int(1)).unwrap();
            let name = arguments.as_array().unwrap().get(&Key::Int(0)).unwrap();
            guard(&self.0).push(name.to_php_string().unwrap().to_string_lossy().into_owned());
        }
        Ok(())
    }
}

#[test]
fn testTracedClientsAreAvailableInDefaultPriorityCompilerPass() {
    let traced = Arc::new(Mutex::new(Vec::new()));
    let build = Arc::clone(&traced);
    TestKernel::new(
        "Symfony\\Component\\HttpClient\\Tests\\TestTracedClientsCompilerPassKernel",
        &bundle_registry(classes),
        || [Arc::new(HttpClientBundle::bundle()) as _],
    )
    .with_build(move |container| {
        container.add_compiler_pass(
            Pass::new(TracedClients(Arc::clone(&build))),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    })
    .with_configuration(|container| {
        container
            .services()?
            .set(Some("profiler"), Some("stdClass"))?;
        Ok(())
    })
    .boot();

    assert_eq!(["http_client"], guard(&traced)[..]);
}

#[test]
fn testShutdownClosesTheConnectionsOfClientsInAReferenceCycle() {
    let _server = set_up();
    let registry = bundle_registry(|registry| {
        classes(registry);
        registry.add_class(
            ClassMetadata::class(HTTP_CLIENT).with_method(
                MethodMetadata::public("create")
                    .with_static(true)
                    .with_implementation(|arguments: &PhpArray| {
                        let options = argument(arguments, 0, "defaultOptions");
                        let options = options.as_array().cloned().unwrap_or_default();
                        let client = CurlHttpClient::new(options, 6, 0).unwrap();
                        Ok(SharedClient::new(CURL_HTTP_CLIENT, client, None).to_value())
                    }),
            ),
        );
    });
    let kernel = TestKernel::new(
        "Symfony\\Component\\HttpClient\\Tests\\ShutdownHttpClientKernel",
        &registry,
        || [Arc::new(HttpClientBundle::bundle()) as _],
    )
    .in_dir(&Arc::new(VarDir::new()))
    .with_configuration(configure_shutdown_kernel)
    .boot();

    let transport = client(&kernel, "test.transport")
        .downcast::<CurlHttpClient>()
        .expect("a CurlHttpClient");
    let value = get(&kernel, "test.client_holder");
    let holder = Service::<ClientHolder>::of(&value).unwrap();
    let answer = holder
        .client
        .request("GET", b"/", PhpArray::new())
        .unwrap()
        .to_array(true)
        .unwrap();
    assert_eq!(
        Some(&Value::from("GET")),
        answer.get(&Key::from("REQUEST_METHOD"))
    );
    assert!(transport.client_state().has_handle());

    let object = Arc::downgrade(value.as_object().unwrap());
    drop(value);

    kernel.shutdown().unwrap();

    // the cycle keeps the holder and its clients
    let value = Value::Object(object.upgrade().expect("the holder"));
    assert!(!transport.client_state().has_handle());

    // breaks the cycle
    let this = std::mem::take(&mut *guard(
        &Service::<ClientHolder>::of(&value).unwrap().this,
    ));
    drop(this);
}

/// `configureContainer($container)` of `ShutdownHttpClientKernel`.
fn configure_shutdown_kernel(container: &ContainerConfigurator) -> Result<()> {
    container.extension(
        "http_client",
        php_array!["scoped_clients" => php_array![
            "scoped_client" => php_array!["base_uri" => "http://127.0.0.1:8057/"],
        ]],
        false,
    )?;

    let services = container.services()?;
    services.set(Some("profiler"), Some("stdClass"))?;
    services
        .set(Some("test.client_holder"), Some(CLIENT_HOLDER))?
        .args(php_array![service("scoped_client")])?
        .public()?;
    public_aliases(container, &[("test.transport", "http_client.transport")])
}

/// `createContainer()`.
fn create_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(bundle_registry(classes));
    container.set_parameter("kernel.debug", false).unwrap();
    container
}

#[test]
fn testTheCachePoolAndTheDataCollectorGoWithWhatTheyNeed() {
    let configs = [Value::Array(PhpArray::new())];
    let mut container = load(&HttpClientBundle::bundle(), &configs, create_container()).unwrap();

    RemoveMissingDependenciesPass
        .process(&mut container)
        .unwrap();
    assert!(
        !container.has_definition("cache.http_client.pool"),
        "dropped without \"cache.app\""
    );
    assert!(
        !container.has_definition("cache.http_client"),
        "and the tag-aware adapter goes with the pool"
    );
    assert!(
        !container.has_definition("data_collector.http_client"),
        "dropped without \"profiler\""
    );

    let mut container = create_container();
    container.register("cache.app", None).unwrap();
    container.register("profiler", None).unwrap();
    let mut container = load(&HttpClientBundle::bundle(), &configs, container).unwrap();

    RemoveMissingDependenciesPass
        .process(&mut container)
        .unwrap();
    assert!(container.has_definition("cache.http_client.pool"));
    assert!(container.has_definition("cache.http_client"));
    assert!(container.has_definition("data_collector.http_client"));
}

#[test]
fn testNothingIsRegisteredWhenDisabled() {
    let container = load(
        &HttpClientBundle::bundle(),
        &[Value::Array(php_array!["enabled" => false])],
        ContainerBuilder::new(),
    )
    .unwrap();

    assert!(!container.has_definition("http_client"));
    assert!(!container.has_definition("http_client.transport"));
    assert!(!container.has_definition("cache.http_client"));
}

/// The extension `framework`, which loads nothing.
struct FrameworkExtension;

impl ExtensionInterface for FrameworkExtension {
    fn load(&self, _: &[Value], _: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        "framework".to_owned()
    }

    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Symfony\\Component\\DependencyInjection\\Extension\\Extension@anonymous"
    }
}

/// `loadExtension($config, $frameworkConfigs)`, with the environment
/// variables `env`.
fn load_extension_with(
    config: PhpArray,
    framework_configs: &[PhpArray],
    env: &[(&str, &str)],
) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(bundle_registry(classes));
    let mut globals = symfony_dotenv::Globals::default();
    for (name, value) in env {
        globals.env.insert(*name, Value::from(*value));
    }
    container.set_env_var_resolver(Arc::new(GlobalsEnvVarResolver(Arc::new(Mutex::new(
        globals,
    )))));
    container.set_parameter("kernel.debug", false).unwrap();
    container.set_parameter("app.test", true).unwrap();
    container.register_extension(
        HttpClientBundle::bundle()
            .get_container_extension()
            .unwrap()
            .unwrap(),
    );
    container
        .load_from_extension("http_client", Some(config))
        .unwrap();

    if !framework_configs.is_empty() {
        container.register_extension(Arc::new(FrameworkExtension));
        for config in framework_configs {
            container
                .load_from_extension("framework", Some(config.clone()))
                .unwrap();
        }
    }

    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();
    container
}

/// `loadExtension($config, $frameworkConfigs)`.
fn load_extension(config: PhpArray, framework_configs: &[PhpArray]) -> ContainerBuilder {
    load_extension_with(config, framework_configs, &[])
}

#[test]
fn testTheRecorderIsWiredWhenEnabled() {
    let container = load_extension(
        php_array![
            "default_options" => php_array!["headers" => php_array!["X-Foo" => "bar"]],
            "recorder" => php_array![
                "enabled" => true,
                "redact" => php_array!["X-Custom-Secret", "sig"],
                "redact_except" => php_array!["code"],
            ],
        ],
        &[],
    );

    assert!(container.has_definition("http_client.recorder"));
    let definition = container.get_definition("http_client.recorder").unwrap();
    assert_eq!(Some(RECORDER_HTTP_CLIENT), definition.class().as_deref());

    assert_eq!(
        Some(php_array!["http_client.transport", Value::Null, 100]),
        definition.decorated_service().map(|d| d.to_array())
    );

    let arguments = definition.arguments();
    assert_eq!(4, arguments.len());
    let arguments: Vec<&Value> = arguments.values().collect();
    assert_eq!(".inner", reference_id(arguments[0]));
    assert_eq!(
        "http_client.recorder.configuration",
        reference_id(arguments[1])
    );
    assert_eq!("http_client.recorder.redactor", reference_id(arguments[2]));

    let transport = container.get_definition("http_client.transport").unwrap();
    assert_eq!(transport.argument(0).unwrap(), *arguments[3]);
    let headers = arguments[3].as_array().unwrap().get(&Key::from("headers"));
    assert_eq!(
        Some(&Value::from("bar")),
        headers
            .unwrap()
            .as_array()
            .unwrap()
            .get(&Key::from("X-Foo"))
    );

    assert_eq!(
        php_array![php_array!["X-Custom-Secret", "sig"], php_array!["code"]],
        container
            .get_definition("http_client.recorder.redactor")
            .unwrap()
            .arguments()
    );
}

#[test]
fn testTheRecorderRedactorCanBeReplaced() {
    let container = load_extension(
        php_array!["recorder" => php_array!["enabled" => true, "redactor" => "my_redactor"]],
        &[],
    );

    assert_eq!(
        "my_redactor",
        container
            .get_alias("http_client.recorder.redactor")
            .unwrap()
            .to_string()
    );
}

#[test]
fn testTheRecorderIsDisabledByDefault() {
    assert!(!load_extension(PhpArray::new(), &[]).has_definition("http_client.recorder"));
}

/// The two assertions of `testTheRecorderIsEnabledWhenFrameworkTestIsEnabled()`
/// and of `testTheRecorderIsDisabledWhenFrameworkTestIsNotEnabled()`.
#[track_caller]
fn assert_recorder(enabled: bool, framework_configs: &[PhpArray]) {
    for config in [
        PhpArray::new(),
        php_array!["recorder" => php_array!["redact" => php_array!["pin"]]],
    ] {
        assert_eq!(
            enabled,
            load_extension(config, framework_configs).has_definition("http_client.recorder")
        );
    }
}

#[rstest]
#[case::enabled(&[php_array!["test" => true]])]
#[case::null(&[php_array!["test" => Value::Null]])]
#[case::parameter(&[php_array!["test" => "%app.test%"]])]
#[case::last_one_wins(&[
    php_array!["test" => false],
    php_array!["test" => true],
    php_array!["secret" => "s3cr3t"],
])]
fn testTheRecorderIsEnabledWhenFrameworkTestIsEnabled(#[case] framework_configs: &[PhpArray]) {
    assert_recorder(true, framework_configs);
}

#[rstest]
#[case::unset(&[php_array!["secret" => "s3cr3t"]])]
#[case::disabled(&[php_array!["test" => false]])]
#[case::last_one_wins(&[php_array!["test" => true], php_array!["test" => false]])]
#[case::undefined_env_var(&[php_array!["test" => "%env(bool:UNDEFINED_FRAMEWORK_TEST)%"]])]
fn testTheRecorderIsDisabledWhenFrameworkTestIsNotEnabled(#[case] framework_configs: &[PhpArray]) {
    assert_recorder(false, framework_configs);
}

#[rstest]
#[case("true", true)]
#[case("false", false)]
fn testFrameworkTestSetByAnEnvVarDrivesTheRecorder(#[case] env: &str, #[case] enabled: bool) {
    let container = load_extension_with(
        PhpArray::new(),
        &[php_array!["test" => "%env(bool:FRAMEWORK_TEST)%"]],
        &[("FRAMEWORK_TEST", env)],
    );

    assert_eq!(enabled, container.has_definition("http_client.recorder"));
}

#[rstest]
#[case::enabling(Value::Bool(true), true)]
#[case::null(Value::Null, true)]
#[case::enabled(Value::Array(php_array!["enabled" => true]), true)]
#[case::disabling(Value::Bool(false), false)]
#[case::disabled(
    Value::Array(php_array!["enabled" => false, "redact" => php_array!["pin"]]),
    false
)]
fn testAnExplicitRecorderConfigWinsOverFrameworkTest(
    #[case] recorder: Value,
    #[case] enabled: bool,
) {
    for test in [true, false] {
        let container = load_extension(
            php_array!["recorder" => recorder.clone()],
            &[php_array!["test" => test]],
        );
        assert_eq!(enabled, container.has_definition("http_client.recorder"));
    }
}

#[test]
fn testTheTagAwareCacheIsReset() {
    let configs = [Value::Array(PhpArray::new())];
    let container = load(&HttpClientBundle::bundle(), &configs, create_container()).unwrap();

    let definition = container.get_definition("cache.http_client").unwrap();
    assert_eq!(
        Some(&Value::Array(php_array![
            php_array!["method" => "reset", "on_shutdown" => "flag"],
        ])),
        definition.tags().get(&Key::from("kernel.reset"))
    );
}

/// Not in upstream: the recipes of nyholm/psr7 and php-http/discovery add a
/// PSR-17 factory service, which the PSR-18 client gets from the container.
#[rstest]
#[case::nyholm_psr18("Nyholm\\Psr7\\Factory\\Psr17Factory", "Psr18Client")]
#[case::nyholm_httplug("Nyholm\\Psr7\\Factory\\Psr17Factory", "HttplugClient")]
#[case::discovery_psr18("Http\\Discovery\\Psr17Factory", "Psr18Client")]
#[case::discovery_httplug("Http\\Discovery\\Psr17Factory", "HttplugClient")]
fn a_client_takes_the_factory_service_of_a_recipe(#[case] factory: &str, #[case] client: &str) {
    let class = format!("Symfony\\Component\\HttpClient\\{client}");
    let mut container = create_container();
    container.register("factory", Some(factory)).unwrap();
    let transport = CurlHttpClient::new(PhpArray::new(), 6, 0).unwrap();
    let transport = SharedClient::new(CURL_HTTP_CLIENT, transport, None).to_value();
    container.set("transport", Some(transport)).unwrap();
    container
        .register("client", Some(&class))
        .unwrap()
        .set_arguments(php_array![
            reference("transport"),
            reference("factory"),
            reference("factory")
        ]);

    let made = container.get("client", InvalidBehavior::Exception).unwrap();

    assert_eq!(Some(class), made.map(|client| client.debug_type()));
}

/// Not in upstream: a service has the interfaces of its class.
#[rstest]
#[case::psr18("Psr18Client", "Psr\\Http\\Client\\ClientInterface")]
#[case::httplug("HttplugClient", "Psr\\Http\\Client\\ClientInterface")]
#[case::httplug_async("HttplugClient", "Http\\Client\\HttpAsyncClient")]
#[case::httplug_factory("HttplugClient", "Psr\\Http\\Message\\RequestFactoryInterface")]
fn a_client_has_the_interfaces_of_its_class(#[case] client: &str, #[case] interface: &str) {
    let class = format!("Symfony\\Component\\HttpClient\\{client}");
    let mut container = create_container();
    container.register("client", Some(&class)).unwrap();

    let made = container.get("client", InvalidBehavior::Exception).unwrap();

    assert_instance_of(interface, &made.unwrap());
}

/// Not in upstream: `new Psr18Client()` and `new HttplugClient()` by class
/// name make the default client.
#[rstest]
#[case::psr18("Psr18Client")]
#[case::httplug("HttplugClient")]
fn a_client_without_arguments_has_the_default_transport(#[case] client: &str) {
    let class = format!("Symfony\\Component\\HttpClient\\{client}");
    let mut container = create_container();
    container.register("client", Some(&class)).unwrap();

    let made = container.get("client", InvalidBehavior::Exception).unwrap();

    assert_eq!(Some(class), made.map(|client| client.debug_type()));
}

/// A reference to the service `id`.
fn reference(id: &str) -> Value {
    symfony_dependency_injection::reference::Reference::new(id).into()
}
