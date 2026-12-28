//! `TestContainer` on a booted kernel: `TestServiceContainerTest`'s
//! assertions, on a kernel that loads that test case's `services.yml`
//! (`Tests/Functional/app/TestServiceContainer/services.yml`) with
//! `test.php`'s two services and `FrameworkBundle`'s two test passes, but
//! without the rest of `FrameworkBundle`.
//!
//! `TestServiceContainerTest` itself stays pending: its kernel's
//! `framework.yml` enables validation and forms, whose cache warmers
//! need symfony/validator at run time.
//!
//! Upstream: none

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::{
    TestServiceContainerRealRefPass, TestServiceContainerWeakRefPass,
};
use php2rs_rustfony_framework_bundle::test::{
    KernelTestCase, KernelTestCaseHooks, TestContainer, TestKernel,
};
use symfony_config::file_locator::FileLocator;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::Reference;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, PropertyMetadata, Visibility,
};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::loader::{SharedContainer, YamlFileLoader};
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};

const NS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\TestServiceContainer\\";

fn class(name: &str) -> String {
    format!("{NS}{name}")
}

/// `Tests/Functional/app/TestServiceContainer`, when `upstream/` is
/// fetched.
fn case_dir() -> Option<String> {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/symfony/framework-bundle/Tests/Functional/app/TestServiceContainer"
    );
    if std::path::Path::new(dir).join("services.yml").is_file() {
        Some(dir.replace('\\', "/"))
    } else {
        eprintln!("skipped: upstream/symfony/framework-bundle is not fetched");
        None
    }
}

/// `class PublicService`: its constructor keeps its arguments.
#[derive(Debug)]
struct PublicService(PhpArray);

impl PhpObject for PublicService {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\TestServiceContainer\\PublicService"
    }

    fn properties(&self) -> PhpArray {
        self.0.clone()
    }
}

fn classes() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    php2rs_rustfony_framework_bundle::test::register_classes(&mut registry);
    registry.add_class(ClassMetadata::interface(
        "Symfony\\Component\\HttpKernel\\KernelInterface",
    ));
    registry.add_class(ClassMetadata::class("stdClass"));
    for interface in [
        "Psr\\Container\\ContainerInterface",
        "Symfony\\Component\\DependencyInjection\\ContainerInterface",
        "Symfony\\Contracts\\Service\\ResetInterface",
    ] {
        registry.add_class(ClassMetadata::interface(interface));
    }
    registry.add_class(
        ClassMetadata::class("Symfony\\Component\\DependencyInjection\\Container").with_interfaces(
            &[
                "Symfony\\Component\\DependencyInjection\\ContainerInterface",
                "Symfony\\Contracts\\Service\\ResetInterface",
            ],
        ),
    );
    for name in [
        "NonPublicService",
        "UnusedPrivateService",
        "ResettableService",
    ] {
        registry.add_class(ClassMetadata::class(&class(name)));
    }
    // services.yml's controller, which these tests do not use.
    registry.add_class(ClassMetadata::class(
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\TestStateController",
    ));
    registry.add_class(
        ClassMetadata::class(&class("PrivateService")).with_property(PropertyMetadata {
            name: "inner".to_owned(),
            visibility: Visibility::Public,
            default: Some(Value::Null),
            ..PropertyMetadata::default()
        }),
    );
    registry.add_class(
        ClassMetadata::class(&class("PublicService")).with_constructor(|arguments| {
            let argument = |i: i64| arguments.get(&Key::Int(i)).cloned().unwrap_or_default();
            Ok(Value::new_object(PublicService(php_array![
                "nonPublicService" => argument(0),
                "privateService" => argument(1),
                "decorated" => argument(2),
                "nonSharedService" => argument(3),
                "nonSharedAlias" => argument(4),
            ])))
        }),
    );
    registry
}

/// A kernel with `services.yml`, `test.php`'s two services and
/// `FrameworkBundle`'s test passes.
struct TestServiceContainerKernel {
    dir: String,
    var_dir: String,
    classes: Arc<ClassRegistry>,
}

impl KernelSubclass for TestServiceContainerKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\app\\AppKernel"
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn build(&self, _kernel: &AppKernel<Self>, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(TestServiceContainerWeakRefPass::new()),
            PassType::BeforeRemoving,
            -32,
        )?;
        container.add_compiler_pass(
            Pass::new(TestServiceContainerRealRefPass::new()),
            PassType::AfterRemoving,
            0,
        )?;
        Ok(())
    }

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        {
            let mut c = container.lock().unwrap_or_else(PoisonError::into_inner);
            c.register(
                "kernel",
                Some("Symfony\\Component\\HttpKernel\\KernelInterface"),
            )?
            .set_synthetic(true)
            .set_public(true);
            c.register(
                "test.service_container",
                Some("Symfony\\Bundle\\FrameworkBundle\\Test\\TestContainer"),
            )?
            .set_public(true)
            .add_argument(Reference::new("kernel"))
            .add_argument("test.private_services_locator");
            c.register(
                "test.private_services_locator",
                Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
            )?
            .set_public(true)
            .add_argument(Value::Array(PhpArray::new()));
        }
        let loader = YamlFileLoader::new(
            container.clone(),
            Arc::new(FileLocator::new([self.dir.clone()])),
            None,
            false,
        );
        loader
            .load(&Value::from("services.yml"), None)
            .map_err(|e| symfony_dependency_injection::loader::from_config_error(&e))?;
        Ok(())
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(self.dir.clone())
    }

    fn get_cache_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache", self.var_dir))
    }

    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/logs", self.var_dir)))
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

struct Hooks {
    dir: String,
    var_dir: String,
}

impl KernelTestCaseHooks for Hooks {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\TestServiceContainerTest"
    }

    fn create_kernel(
        &self,
        _test: &KernelTestCase<Self>,
        _options: &PhpArray,
    ) -> Result<TestKernel> {
        let kernel: TestKernel = Kernel::create(
            "test",
            false,
            TestServiceContainerKernel {
                dir: self.dir.clone(),
                var_dir: self.var_dir.clone(),
                classes: Arc::new(classes()),
            },
        )?;
        Ok(kernel)
    }
}

static RUN: AtomicUsize = AtomicUsize::new(0);

/// Boots the kernel and runs `test` on its test container.
fn with_container(test: impl FnOnce(&KernelTestCase<Hooks>, &TestContainer)) {
    let Some(dir) = case_dir() else {
        return;
    };
    let var_dir = std::env::temp_dir()
        .join(format!(
            "FBTestContainer-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ))
        .to_string_lossy()
        .replace('\\', "/");
    let case = KernelTestCase::new(Hooks {
        dir,
        var_dir: var_dir.clone(),
    });
    case.boot_kernel(&PhpArray::new()).unwrap();
    case.with_test_container(|container| {
        test(&case, container);
        Ok(())
    })
    .unwrap();
    case.tear_down().unwrap();
    let _ = std::fs::remove_dir_all(&var_dir);
}

fn std_class() -> Value {
    Value::new_object(symfony_dependency_injection::service_object::ServiceObject::new("stdClass"))
}

fn get(container: &TestContainer, id: &str) -> Value {
    container
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default()
}

fn property(object: &Value, name: &str) -> Value {
    match object {
        Value::Object(o) => o.property(name.as_bytes()).unwrap_or_default(),
        _ => Value::Null,
    }
}

#[test]
fn private_services_are_available() {
    with_container(|_, container| {
        assert!(container.has(&class("PublicService")).unwrap());
        assert!(container.has(&class("NonPublicService")).unwrap());
        assert!(container.has(&class("PrivateService")).unwrap());
        assert!(container.has("private_service").unwrap());
        assert!(!container.has(&class("UnusedPrivateService")).unwrap());
    });
}

#[test]
fn private_services_can_be_set() {
    with_container(|_, container| {
        let service = std_class();
        container.set("private_service", service.clone()).unwrap();
        assert!(get(container, "private_service").identical(&service));

        let e = container.set("private_service", std_class()).unwrap_err();
        assert_eq!(
            (e.class(), e.message()),
            (
                "Symfony\\Component\\DependencyInjection\\Exception\\InvalidArgumentException"
                    .to_owned(),
                "The \"private_service\" service is already initialized, you cannot replace it."
                    .to_owned()
            )
        );
    });
}

#[test]
fn private_services_are_initialized_after_being_created() {
    with_container(|_, container| {
        assert!(!container.initialized(&class("PrivateService")).unwrap());
        assert!(!container.initialized("private_service").unwrap());
        assert!(!container.initialized(&class("NonPublicService")).unwrap());
        assert!(
            !container
                .initialized(&class("UnusedPrivateService"))
                .unwrap()
        );
        assert!(!container.initialized("unknown").unwrap());
        assert!(!container.initialized("service_container").unwrap());

        get(container, &class("PrivateService"));

        assert!(container.initialized(&class("PrivateService")).unwrap());
        assert!(container.initialized("private_service").unwrap());
        assert!(!container.initialized(&class("NonPublicService")).unwrap());
    });
}

#[test]
fn private_services_are_initialized_after_being_set() {
    with_container(|case, container| {
        container.set("private_service", Value::Null).unwrap();
        assert!(!container.initialized("private_service").unwrap());

        let service = std_class();
        container.set("private_service", service.clone()).unwrap();

        assert!(container.initialized("private_service").unwrap());
        assert!(container.initialized(&class("PrivateService")).unwrap());
        assert!(get(container, "private_service").identical(&service));

        case.kernel()
            .unwrap()
            .get_container()
            .unwrap()
            .as_container()
            .unwrap()
            .reset();

        assert!(!container.initialized("private_service").unwrap());
        assert!(!container.initialized(&class("PrivateService")).unwrap());
    });
}

#[test]
fn public_services_are_initialized_through_private_aliases() {
    with_container(|_, container| {
        assert!(!container.initialized(&class("PublicService")).unwrap());
        assert!(!container.initialized("private_public_alias").unwrap());

        get(container, &class("PublicService"));

        assert!(container.initialized(&class("PublicService")).unwrap());
        assert!(container.initialized("private_public_alias").unwrap());
    });
}

#[test]
fn decorated_services_are_initialized_after_the_decorator_is_created() {
    with_container(|_, container| {
        let service = Value::new_object(
            symfony_dependency_injection::service_object::ServiceObject::new(class(
                "PrivateService",
            )),
        );
        container.set("decorated", service.clone()).unwrap();

        assert!(container.initialized("decorator.inner").unwrap());
        assert!(!container.initialized("decorated").unwrap());
        assert!(!container.initialized("decorator").unwrap());
        assert!(property(&get(container, "decorated"), "inner").identical(&service));
        assert!(container.initialized("decorated").unwrap());
        assert!(container.initialized("decorator").unwrap());
    });
}

#[test]
fn non_shared_services_are_not_initialized() {
    with_container(|_, container| {
        assert!(!container.initialized("non_shared_service").unwrap());
        get(container, "non_shared_service");
        assert!(!container.initialized("non_shared_service").unwrap());
    });
}

#[test]
fn set_decorated_service() {
    with_container(|_, container| {
        let service = Value::new_object(
            symfony_dependency_injection::service_object::ServiceObject::new(class(
                "PrivateService",
            )),
        );
        container.set("decorated", service.clone()).unwrap();
        assert!(property(&get(container, "decorated"), "inner").identical(&service));
    });
}

fn set_non_shared_service(service_id: &str) {
    with_container(|_, container| {
        let service1 = std_class();
        let service2 = std_class();
        let pool = std::sync::Mutex::new(vec![service1.clone(), service2.clone()]);
        container
            .set(
                service_id,
                Closure::object(move |_| {
                    Ok(pool
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .pop()
                        .unwrap_or_default())
                }),
            )
            .unwrap();

        let public = get(container, &class("PublicService"));
        assert!(property(&public, "nonSharedService").identical(&service2));
        assert!(property(&public, "nonSharedAlias").identical(&service1));
    });
}

#[test]
fn set_non_shared_service_by_its_id() {
    set_non_shared_service("non_shared_service");
}

#[test]
fn set_non_shared_service_by_its_alias() {
    set_non_shared_service("non_shared_alias");
}

#[test]
fn a_non_shared_service_is_replaced_by_a_closure_only() {
    with_container(|_, container| {
        let e = container
            .set("non_shared_service", std_class())
            .unwrap_err();
        assert_eq!(
            e.message(),
            "The \"non_shared_service\" service is non-shared and must be replaced by a closure that should act as a factory."
        );
    });
}

#[test]
fn the_kernel_is_not_set_after_tear_down() {
    with_container(|_, _| {});
    let Some(dir) = case_dir() else {
        return;
    };
    let case = KernelTestCase::new(Hooks {
        dir,
        var_dir: std::env::temp_dir().to_string_lossy().into_owned(),
    });
    case.tear_down().unwrap();
    assert!(case.class().is_none());
    assert!(case.kernel().is_none());
    assert!(!case.booted());
}
