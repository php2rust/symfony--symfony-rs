//! Port of Symfony\Bundle\DebugBundle\Tests\DependencyInjection\DebugExtensionTest.php.
//!
//! The container's class registry has the bundle's service constructors
//! ([`php2rs_rustfony_debug_bundle::services`]) and the test's `RequestStack`.
//!
//! Upstream: symfony/debug-bundle Tests/DependencyInjection/DebugExtensionTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_debug_bundle::dependency_injection::DebugExtension;
use php2rs_rustfony_debug_bundle::dependency_injection::compiler::DumpDataCollectorPass;
use php2rs_rustfony_debug_bundle::services::{
    CLI_DUMPER, CONNECTION, DUMP_DATA_COLLECTOR, DUMP_SERVER,
};
use rstest::rstest;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::kernel::BundleInterface as BaseBundleInterface;
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, ParameterBag, Result};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::{self, RequestStackObject};
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelMethods as _, KernelSubclass};

/// `DebugBundle::class`.
const DEBUG_BUNDLE: &str = "Symfony\\Bundle\\DebugBundle\\DebugBundle";

/// `__DIR__` of upstream's test.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");

/// The classes the container creates.
fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    php2rs_rustfony_debug_bundle::services::register_classes(&mut registry);
    registry.add_class(
        ClassMetadata::class(request_stack_object::CLASS)
            .with_constructor(|_| Ok(RequestStackObject::value(RequestStack::default()))),
    );
    Arc::new(registry)
}

/// The installed version of the bundle, which the configuration's
/// documentation URL names.
fn set_installed_versions() {
    symfony_config::composer::set_installed_versions([("symfony/debug-bundle", Some("8.2.0.0"))]);
}

/// `createContainer()`.
fn create_container() -> ContainerBuilder {
    set_installed_versions();
    let parameters = php_array![
        "kernel.cache_dir" => DIR,
        "kernel.build_dir" => DIR,
        "kernel.charset" => "UTF-8",
        "kernel.debug" => true,
        "kernel.project_dir" => DIR,
        "kernel.bundles" => php_array!["DebugBundle" => DEBUG_BUNDLE],
    ];
    let mut container =
        ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).unwrap());
    container.set_class_registry(registry());
    container
}

/// `compileContainer($container)`.
fn compile_container(container: &mut ContainerBuilder) {
    let config = container.get_compiler_pass_config();
    config.set_optimization_passes(Vec::new());
    config.set_removing_passes(Vec::new());
    config.set_after_removing_passes(Vec::new());
    container.compile(false).unwrap();
}

/// `registerExtension(new DebugExtension())` and
/// `loadFromExtension('debug', $config)`.
fn load(container: &mut ContainerBuilder, config: PhpArray) {
    container.register_extension(Arc::new(DebugExtension::new()));
    container
        .load_from_extension("debug", Some(config))
        .unwrap();
}

/// `$container->get($id)`.
fn get(container: &mut ContainerBuilder, id: &str) -> Value {
    container
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

#[test]
fn testLoadWithoutConfiguration() {
    let mut container = create_container();
    load(&mut container, PhpArray::new());
    compile_container(&mut container);

    let expected_tags = php_array![php_array![
        "id" => "dump",
        "template" => "@Debug/Profiler/dump.html.twig",
        "priority" => 240,
    ]];

    assert_eq!(
        expected_tags,
        container
            .get_definition("data_collector.dump")
            .unwrap()
            .tag("data_collector")
    );
}

#[test]
fn testUnsetClosureFileInfoShouldBeRegisteredInVarCloner() {
    let mut container = create_container();
    load(&mut container, PhpArray::new());
    compile_container(&mut container);

    let definition = container.get_definition("var_dumper.cloner").unwrap();

    let expected = Value::Array(php_array![
        "Closure" => "Symfony\\Component\\VarDumper\\Caster\\ReflectionCaster::unsetClosureFileInfo",
    ]);
    let called = definition.method_calls().values().any(|call| {
        let Value::Array(call) = call else {
            return false;
        };
        let mut parts = call.values();
        let method = parts.next();
        let argument = parts.next().and_then(|arguments| match arguments {
            Value::Array(arguments) => arguments.values().next().cloned(),
            _ => None,
        });
        method == Some(&Value::from("addCasters")) && argument.as_ref() == Some(&expected)
    });

    assert!(called);
}

#[rstest]
#[case::tcp(Some("tcp://localhost:1234"), "tcp://localhost:1234", None)]
#[case::null(None, "", None)]
#[case::stderr(Some("php://stderr"), "", Some("php://stderr"))]
fn testServicesUsingDumpDestinationCreation(
    #[case] dump_destination: Option<&str>,
    #[case] expected_host: &str,
    #[case] expected_output: Option<&str>,
) {
    let mut container = create_container();
    load(
        &mut container,
        php_array!["dump_destination" => dump_destination.map_or(Value::Null, Value::from)],
    );
    container
        .set_alias("dump_server_public", "var_dumper.dump_server")
        .unwrap()
        .set_public(true);
    container
        .set_alias("server_conn_public", "var_dumper.server_connection")
        .unwrap()
        .set_public(true);
    container
        .set_alias("cli_dumper_public", "var_dumper.cli_dumper")
        .unwrap()
        .set_public(true);
    container
        .register("request_stack", Some(request_stack_object::CLASS))
        .unwrap();
    compile_container(&mut container);

    let argument = |container: &ContainerBuilder, id: &str| {
        container.find_definition(id).unwrap().argument(0).unwrap()
    };

    let dump_server = get(&mut container, "dump_server_public");
    assert!(dump_server.as_object().unwrap().instance_of(DUMP_SERVER));
    assert_eq!(
        Value::from(expected_host),
        argument(&container, "dump_server_public")
    );

    let server_conn = get(&mut container, "server_conn_public");
    assert!(server_conn.as_object().unwrap().instance_of(CONNECTION));
    assert_eq!(
        Value::from(expected_host),
        argument(&container, "server_conn_public")
    );

    let cli_dumper = get(&mut container, "cli_dumper_public");
    assert!(cli_dumper.as_object().unwrap().instance_of(CLI_DUMPER));
    assert_eq!(
        expected_output.map_or(Value::Null, Value::from),
        argument(&container, "cli_dumper_public")
    );
}

/// `new ContainerBuilder()` with the two parameters that the extension
/// reads: its parameter bag knows the `%env()%` placeholders.
fn env_container() -> ContainerBuilder {
    set_installed_versions();
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container.set_parameter("kernel.debug", true).unwrap();
    container
        .set_parameter("kernel.bundles", php_array!["DebugBundle" => DEBUG_BUNDLE])
        .unwrap();
    container
}

/// `$container->findDefinition('dump_server_public')->getArgument(0)` with
/// the destination `tcp://%env(VAR_DUMPER_SERVER)%`.
fn dump_server_host(container: &mut ContainerBuilder) -> Value {
    load(
        container,
        php_array!["dump_destination" => "tcp://%env(VAR_DUMPER_SERVER)%"],
    );
    container
        .set_alias("dump_server_public", "var_dumper.dump_server")
        .unwrap()
        .set_public(true);
    container
        .register("request_stack", Some(request_stack_object::CLASS))
        .unwrap();
    compile_container(container);

    container
        .find_definition("dump_server_public")
        .unwrap()
        .argument(0)
        .unwrap()
}

#[test]
fn testDumpDestinationUsesDefaultVarDumperServer() {
    let mut container = env_container();

    assert_eq!(
        Value::from("tcp://127.0.0.1:9912"),
        dump_server_host(&mut container)
    );
}

#[test]
fn testDumpDestinationUsesUserDefinedVarDumperServer() {
    let mut container = env_container();
    container
        .set_parameter("env(VAR_DUMPER_SERVER)", "192.168.0.1:1234")
        .unwrap();

    assert_eq!(
        Value::from("tcp://192.168.0.1:1234"),
        dump_server_host(&mut container)
    );
    assert_eq!(
        Value::from("192.168.0.1:1234"),
        container.get_parameter("env(VAR_DUMPER_SERVER)").unwrap()
    );
}

/// `new class('dev', true) extends Kernel`. PHP names it
/// `<parent>@anonymous`, a NUL byte, its file and line.
struct AnonymousKernel {
    class: String,
    classes: Arc<ClassRegistry>,
}

impl AnonymousKernel {
    fn new() -> Self {
        let class = format!(
            "Symfony\\Component\\HttpKernel\\Kernel@anonymous\0{DIR}/DependencyInjection/DebugExtensionTest.php:115$0"
        );
        let mut classes = ClassRegistry::new();
        classes.add_class(
            ClassMetadata::class(&class).with_parent("Symfony\\Component\\HttpKernel\\Kernel"),
        );
        Self {
            class,
            classes: Arc::new(classes),
        }
    }
}

impl KernelSubclass for AnonymousKernel {
    fn class(&self) -> &str {
        &self.class
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(Arc::clone(&self.classes))
    }

    fn register_bundles(
        &self,
        _kernel: &AppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BaseBundleInterface>>> {
        Ok(Vec::new())
    }

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        _container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        Ok(())
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(DIR.to_owned())
    }
}

#[test]
fn testRuntimeModeIsNotSetIfParameterDoesNotExist() {
    set_installed_versions();
    let kernel = Kernel::create("dev", true, AnonymousKernel::new()).unwrap();
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
        .get_parameter_bag_mut()
        .add(&kernel.parent_get_kernel_parameters().unwrap())
        .unwrap();
    load(&mut container, PhpArray::new());
    container
        .add_compiler_pass(
            Pass::new(DumpDataCollectorPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    compile_container(&mut container);

    let shared = Arc::new(Mutex::new(container));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    let collector = get(&mut shared.lock().unwrap(), "data_collector.dump");
    assert!(
        collector
            .as_object()
            .unwrap()
            .instance_of(DUMP_DATA_COLLECTOR)
    );
}
