//! Tests/Kernel/KernelTest.php at symfony/dependency-injection v8.2.2.
//! Names and assertions are PHPUnit's; each test has its own project
//! directory.
//!
//! The kernel keeps its compiled container in memory (see
//! `kernel_trait.rs`), so the tests of the dumped container's files and
//! of the freed container builder are n/a in the manifest;
//! `testTheEventDispatcherReleasesItsListenersWhenTheKernelShutsDown` is
//! in symfony/event-dispatcher's tests.
//!
//! Upstream: symfony/dependency-injection Tests/Kernel/KernelTest.php

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::ServiceClosureArgument;
use php2rs_rustfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata,
};
use php2rs_rustfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use php2rs_rustfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, KernelSubclass, SERVICES_BUNDLE, ServicesBundle,
};
use php2rs_rustfony_dependency_injection::object::downcast;
use php2rs_rustfony_dependency_injection::service_locator::SERVICE_LOCATOR_CLASS;
use php2rs_rustfony_dependency_injection::service_object::{
    call_method, is_uninitialized_lazy_object,
};
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, Error, ErrorKind, InvalidBehavior, Reference, Result, ServiceObject,
};
use symfony_dotenv::Globals;

const SHUTDOWN_AWARE_SERVICE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\ShutdownAwareService";
const CONTAINER: &str = "Symfony\\Component\\DependencyInjection\\Container";
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";
const SHUTDOWN_INTERFACE: &str = "Symfony\\Contracts\\Service\\ShutdownInterface";

/// `$this->projectDir`, removed when dropped.
struct ProjectDir(PathBuf);

impl ProjectDir {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sf_di_kernel_{test}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().replace('\\', "/")
    }
}

impl Drop for ProjectDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The kernel subclasses of the test.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Variant {
    Test,
    Broken,
    ShutdownFlag,
    CompilerPass,
}

struct TestKernel {
    variant: Variant,
    project_dir: String,
}

type Kernel = Arc<AbstractKernel<TestKernel>>;

/// `new $class($this->projectDir)`.
fn kernel(variant: Variant, project_dir: &ProjectDir) -> Kernel {
    AbstractKernel::with_globals(
        "test",
        false,
        TestKernel {
            variant,
            project_dir: project_dir.path(),
        },
        Arc::new(Mutex::new(Globals::new())),
    )
    .unwrap()
}

/// `new ShutdownAwareService()`: `$calls` has the flag of each call.
fn shutdown_aware_service() -> Value {
    let call = |service: &ServiceObject, arguments: &[Value]| {
        let mut calls = match service.property("calls") {
            Some(Value::Array(calls)) => calls,
            _ => PhpArray::new(),
        };
        let shutdown = arguments.first().cloned().unwrap_or(Value::Bool(false));
        calls.push(shutdown).unwrap();
        service.set_property("calls", Value::Array(calls));
        Ok(Value::Null)
    };
    ServiceObject::new(SHUTDOWN_AWARE_SERVICE)
        .implements(SHUTDOWN_INTERFACE)
        .implements(RESET_INTERFACE)
        .with_property("calls", Value::Array(PhpArray::new()))
        .method("reset", call)
        .method("clear", call)
        .into_value()
}

/// `$service->calls`.
#[track_caller]
fn assert_calls(expected: &[bool], service: &Value) {
    let calls = service
        .as_object()
        .unwrap()
        .properties()
        .get(&"calls".into())
        .cloned();
    let expected = PhpArray::list(expected.iter().map(|call| Value::Bool(*call)));
    let expected = Value::Array(expected);
    assert!(expected.identical(calls.as_ref().unwrap()), "{calls:?}");
}

impl KernelSubclass for TestKernel {
    fn class(&self) -> &str {
        match self.variant {
            Variant::Test => "Symfony\\Component\\DependencyInjection\\Tests\\Kernel\\TestKernel",
            Variant::Broken => {
                "Symfony\\Component\\DependencyInjection\\Tests\\Kernel\\BrokenKernel"
            }
            Variant::ShutdownFlag => {
                "Symfony\\Component\\DependencyInjection\\Tests\\Kernel\\ShutdownFlagKernel"
            }
            Variant::CompilerPass => "CompilerPassKernel",
        }
    }

    fn get_project_dir(&self, _kernel: &AbstractKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    fn get_build_dir(&self, _kernel: &AbstractKernel<Self>) -> Result<String> {
        Ok(format!("{}/var/build", self.project_dir))
    }

    fn bundle_classes(&self) -> &BundleClasses {
        static CLASSES: OnceLock<BundleClasses> = OnceLock::new();
        CLASSES.get_or_init(|| {
            BundleClasses::new().with(SERVICES_BUNDLE, Vec::new(), || {
                Arc::new(ServicesBundle::bundle())
            })
        })
    }

    /// `config/bundles.php`, as the test writes it.
    fn bundles_file(&self, _path: &str) -> Option<PhpArray> {
        (self.variant == Variant::ShutdownFlag)
            .then(|| php_array![SERVICES_BUNDLE => php_array!["all" => true]])
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        let mut r = ClassRegistry::new();
        php2rs_rustfony_dependency_injection::container::register_classes(&mut r);
        php2rs_rustfony_dependency_injection::services_resetter::register_classes(&mut r);
        php2rs_rustfony_dependency_injection::service_locator::register_classes(&mut r);
        r.add_class(ClassMetadata::interface(RESET_INTERFACE));
        r.add_class(
            ClassMetadata::interface(SHUTDOWN_INTERFACE).with_interfaces(&[RESET_INTERFACE]),
        );
        r.add_class(
            ClassMetadata::class("stdClass")
                .with_constructor(|_| Ok(ServiceObject::new("stdClass").into_value())),
        );
        r.add_class(
            ClassMetadata::class(SHUTDOWN_AWARE_SERVICE)
                .with_interfaces(&[SHUTDOWN_INTERFACE])
                .with_method(MethodMetadata::public("reset").with_return_type("void"))
                .with_method(MethodMetadata::public("clear").with_return_type("void"))
                .with_constructor(|_| Ok(shutdown_aware_service())),
        );
        Some(Arc::new(r))
    }

    fn build(
        &self,
        _kernel: &AbstractKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        match self.variant {
            Variant::Test => {
                container.register("unused_service", Some("stdClass"))?;
                container
                    .register("public_service", Some("stdClass"))?
                    .set_public(true);
                Ok(())
            }
            Variant::Broken => Err(Error::new(
                ErrorKind::Other("LogicException".to_owned()),
                "Broken build.",
            )),
            Variant::ShutdownFlag => build_shutdown_flag(container),
            Variant::CompilerPass => build_compiler_pass(container),
        }
    }
}

/// Keeps what the lazy services of `service` have, as a parameter.
struct LazyServicesPass;

impl CompilerPassInterface for LazyServicesPass {
    fn class(&self) -> &'static str {
        "LazyServicesPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let locator = container.get("locator", InvalidBehavior::Exception)?;
        let locator = locator.unwrap();
        let service = container.parked(|| call_method(&locator, "get", &["lazy".into()]))?;
        let name = service.as_object().unwrap().class();
        container.set_parameter("found", name)
    }
}

/// A compiler pass gets a service that gets other services later.
fn build_compiler_pass(container: &mut ContainerBuilder) -> Result<()> {
    container.register("lazy", Some("stdClass"))?;
    let lazy = ServiceClosureArgument::new(Value::from(Reference::new("lazy")));
    container
        .register("locator", Some(SERVICE_LOCATOR_CLASS))?
        .set_public(true)
        .set_arguments(php_array![0 => php_array!["lazy" => lazy]]);
    container.add_compiler_pass(Pass::new(LazyServicesPass), PassType::BeforeOptimization, 0)?;
    Ok(())
}

/// `ShutdownFlagKernel::build()`.
fn build_shutdown_flag(container: &mut ContainerBuilder) -> Result<()> {
    let service = Some(SHUTDOWN_AWARE_SERVICE);
    for id in ["shared", "non_shared", "lazy", "unused"] {
        container
            .register(id, service)?
            .set_public(true)
            .set_autoconfigured(true)
            .set_shared(id != "non_shared")
            .set_lazy(id == "lazy");
    }

    container.register("manual", service)?.set_public(true);
    container
        .register("nested", Some(CONTAINER))?
        .set_public(true)
        .set_autoconfigured(true);
    container
        .register("tagged", service)?
        .set_public(true)
        .add_tag("kernel.reset", php_array!["method" => "reset"]);
    for (id, on_shutdown) in [("custom", "flag"), ("shutdown_only", "only")] {
        container
            .register(id, service)?
            .set_public(true)
            .set_shared(false)
            .add_tag(
                "kernel.reset",
                php_array!["method" => "clear", "on_shutdown" => on_shutdown],
            );
    }
    container
        .register("disabled", service)?
        .set_public(true)
        .add_tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_shutdown" => Value::Null],
        );
    Ok(())
}

#[test]
fn testShutdownFlagInDumpedContainer() {
    let project_dir = ProjectDir::new("shutdown_flag");
    std::fs::create_dir_all(project_dir.0.join("config")).unwrap();
    std::fs::write(project_dir.0.join("config/bundles.php"), "<?php return [];").unwrap();

    let kernel = kernel(Variant::ShutdownFlag, &project_dir);
    kernel.parent_boot().unwrap();
    let container = kernel.container().unwrap();
    let get = |id: &str| {
        container
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap()
    };
    let shared = get("shared");
    let first = get("non_shared");
    let second = get("non_shared");
    let custom = get("custom");
    let shutdown_only = get("shutdown_only");
    let disabled = get("disabled");
    let manual = get("manual");
    let tagged = get("tagged");
    let lazy = get("lazy");
    let nested = get("nested");
    let nested_service = shutdown_aware_service();
    let set_nested = || {
        let nested = downcast::<php2rs_rustfony_dependency_injection::Container>(&nested).unwrap();
        nested.set("service", Some(nested_service.clone())).unwrap();
    };
    set_nested();

    let discarded = Arc::downgrade(get("non_shared").as_object().unwrap());
    assert!(discarded.upgrade().is_none());

    call_method(&get("services_resetter"), "reset", &[]).unwrap();

    for service in [&shared, &first, &second, &custom, &disabled, &tagged] {
        assert_calls(&[false], service);
    }
    assert_calls(&[], &manual);
    assert_calls(&[], &shutdown_only);
    assert_calls(&[false], &nested_service);
    set_nested();

    kernel.parent_shutdown().unwrap();
    kernel.parent_shutdown().unwrap();

    for service in [&shared, &first, &second, &custom] {
        assert_calls(&[false, true], service);
    }
    assert_calls(&[false], &shutdown_only);
    assert_calls(&[false, false], &disabled);
    assert_calls(&[false, false], &tagged);
    assert_calls(&[], &manual);
    assert_calls(&[false, true], &nested_service);
    assert!(is_uninitialized_lazy_object(&lazy));
    assert!(!container.initialized("unused"));
}

#[test]
fn testBuildContainerWritesCachedirTag() {
    let project_dir = ProjectDir::new("cachedir_tag");
    let kernel = kernel(Variant::Test, &project_dir);
    kernel.parent_boot().unwrap();

    let subclass = kernel.subclass();
    for dir in [
        subclass.get_cache_dir(&kernel).unwrap(),
        subclass.get_build_dir(&kernel).unwrap(),
    ] {
        let tag = std::fs::read_to_string(format!("{dir}/CACHEDIR.TAG")).unwrap();
        assert!(
            tag.starts_with("Signature: 8a477f597d28d172789f06886806bc55"),
            "{tag}"
        );
    }
}

#[test]
fn testBuildContainerWritesCompilerLogWithoutDebug() {
    let project_dir = ProjectDir::new("compiler_log");
    let kernel = kernel(Variant::Test, &project_dir);
    kernel.parent_boot().unwrap();

    assert!(!kernel.debug());
    let container = kernel.container().unwrap();
    let parameter = |name: &str| {
        let value = container.get_parameter(name).unwrap();
        value
            .to_php_string()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    let compiler_log = format!(
        "{}/{}Compiler.log",
        parameter("kernel.build_dir"),
        parameter("kernel.container_class")
    );
    let log = std::fs::read_to_string(compiler_log).unwrap();
    assert!(
        log.contains("Removed service \"unused_service\"; reason: unused."),
        "{log}"
    );
}

#[test]
fn testBuildContainerDoesNotWriteCompilerLogWhenBuildingFails() {
    let project_dir = ProjectDir::new("broken_build");
    let kernel = kernel(Variant::Broken, &project_dir);

    let e = kernel.parent_boot().unwrap_err();

    assert!(e.instance_of("LogicException"), "{e:?}");
    assert_eq!("Broken build.", e.message());
    let build_dir = kernel.subclass().get_build_dir(&kernel).unwrap();
    let logs = std::fs::read_dir(build_dir)
        .unwrap()
        .filter(|entry| {
            let name = entry.as_ref().unwrap().file_name();
            name.to_string_lossy().ends_with("Compiler.log")
        })
        .count();
    assert_eq!(0, logs);
}

/// No test of PHPUnit: `$container->get()` in a compiler pass.
#[test]
fn a_compiler_pass_uses_a_service_with_lazy_services() {
    let project_dir = ProjectDir::new("compiler_pass");
    let kernel = kernel(Variant::CompilerPass, &project_dir);
    kernel.parent_boot().unwrap();

    let container = kernel.container().unwrap();
    let found = container.get_parameter("found").unwrap();
    assert!(Value::from("stdClass").identical(&found), "{found:?}");
    assert!(!container.initialized("locator"));
}
