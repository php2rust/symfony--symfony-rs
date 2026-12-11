//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\TestServiceContainerTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `TestServiceContainer` test case (`functional_app`). Upstream's
//! `#[Depends('testBootKernel')]` test reads the state `tearDown()`
//! leaves: here it runs `testBootKernel` and `tearDown()` first.
//!
//! The booted containers are also compared with PHP's
//! (`data/functional_kernel.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/TestServiceContainerTest.php

use php_value::value::same_object;
use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_framework_bundle::test::{TestContainer, WebTestCase};

use super::functional_app::{APP_KERNEL, AbstractWebTestCase, DATA, SERVICES, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\TestServiceContainerTest";

const DI_INVALID_ARGUMENT: &str =
    "Symfony\\Component\\DependencyInjection\\Exception\\InvalidArgumentException";

type Case = WebTestCase<AbstractWebTestCase>;

fn service(name: &str) -> String {
    format!("{SERVICES}{name}")
}

/// `static::bootKernel(['test_case' => 'TestServiceContainer'])`.
fn boot(case: &Case) {
    case.boot_kernel(&php_array!["test_case" => "TestServiceContainer"])
        .expect("bootKernel");
}

/// `static::getContainer()`, as the `TestContainer` it is.
fn container<R>(case: &Case, f: impl FnOnce(&TestContainer) -> R) -> R {
    case.with_test_container(|container| Ok(f(container)))
        .expect("getContainer")
}

fn get(container: &TestContainer, id: &str) -> Value {
    container
        .get(id, InvalidBehavior::Exception)
        .expect("get")
        .unwrap_or_default()
}

fn initialized(container: &TestContainer, id: &str) -> bool {
    container.initialized(id).expect("initialized")
}

/// `assertSame()` of two objects.
fn assert_same(expected: &Value, actual: &Value) {
    match (expected, actual) {
        (Value::Object(a), Value::Object(b)) => assert!(same_object(a, b), "not the same object"),
        _ => panic!("objects expected, got {expected:?} and {actual:?}"),
    }
}

/// `$object->$name`.
fn property(object: &Value, name: &str) -> Value {
    symfony_dependency_injection::object::downcast::<ServiceObject>(object)
        .and_then(|o| o.property(name))
        .unwrap_or_default()
}

/// `new \stdClass()`.
fn std_class() -> Value {
    php_value::object::StdClass::object(PhpArray::new())
}

/// `new PrivateService()`.
fn private_service() -> Value {
    ServiceObject::new(service("PrivateService"))
        .with_property("inner", Value::Null)
        .into_value()
}

fn run(name: &str, test: impl FnOnce(&Case)) {
    with_test_case(CLASS, name, test);
}

#[test]
fn testLogicExceptionIfTestConfigIsDisabled() {
    run("logic_exception", |case| {
        case.boot_kernel(&php_array![
            "test_case" => "TestServiceContainer",
            "root_config" => "test_disabled.yml",
            "environment" => "test_disabled",
        ])
        .expect("bootKernel");

        let error = case.get_container().expect_err("a LogicException");
        assert_eq!("LogicException", error.class());
    });
}

#[test]
fn testThatPrivateServicesAreAvailableIfTestConfigIsEnabled() {
    run("available", |case| {
        boot(case);

        let test_container = case.get_container().expect("getContainer");
        assert!(TestContainer::from_value(&test_container).is_some());
        container(case, |c| {
            assert!(c.has(&service("PublicService")).unwrap());
            assert!(c.has(&service("NonPublicService")).unwrap());
            assert!(c.has(&service("PrivateService")).unwrap());
            assert!(c.has("private_service").unwrap());
            assert!(!c.has(&service("UnusedPrivateService")).unwrap());
        });
    });
}

#[test]
fn testThatPrivateServicesCanBeSetIfTestConfigIsEnabled() {
    run("can_be_set", |case| {
        boot(case);

        container(case, |c| {
            let object = std_class();

            c.set("private_service", object.clone()).unwrap();
            assert_same(&object, &get(c, "private_service"));

            let error = c
                .set("private_service", std_class())
                .expect_err("an InvalidArgumentException");
            assert_eq!(DI_INVALID_ARGUMENT, error.class());
            assert_eq!(
                "The \"private_service\" service is already initialized, you cannot replace it.",
                error.message()
            );
        });
    });
}

#[test]
fn testPrivateServicesAreInitializedAfterBeingCreated() {
    run("initialized_after_created", |case| {
        boot(case);

        container(case, |c| {
            assert!(!initialized(c, &service("PrivateService")));
            assert!(!initialized(c, "private_service"));
            assert!(!initialized(c, &service("NonPublicService")));
            assert!(!initialized(c, &service("UnusedPrivateService")));
            assert!(!initialized(c, "unknown"));
            assert!(!initialized(c, "service_container"));

            get(c, &service("PrivateService"));

            assert!(initialized(c, &service("PrivateService")));
            assert!(initialized(c, "private_service"));
            assert!(!initialized(c, &service("NonPublicService")));
        });
    });
}

#[test]
fn testPrivateServicesAreInitializedAfterBeingSet() {
    run("initialized_after_set", |case| {
        boot(case);

        let container = case.get_container().expect("getContainer");
        let c = TestContainer::from_value(&container).expect("a TestContainer");
        c.set("private_service", Value::Null).unwrap();
        assert!(!initialized(c, "private_service"));

        let object = std_class();
        c.set("private_service", object.clone()).unwrap();

        assert!(initialized(c, "private_service"));
        assert!(initialized(c, &service("PrivateService")));
        assert_same(&object, &get(c, "private_service"));

        case.kernel()
            .expect("static::$kernel")
            .get_container()
            .expect("getContainer")
            .as_container()
            .expect("a Container")
            .reset();

        assert!(!initialized(c, "private_service"));
        assert!(!initialized(c, &service("PrivateService")));
    });
}

#[test]
fn testPublicServicesAreInitializedThroughPrivateAliases() {
    run("through_private_aliases", |case| {
        boot(case);

        container(case, |c| {
            assert!(!initialized(c, &service("PublicService")));
            assert!(!initialized(c, "private_public_alias"));

            get(c, &service("PublicService"));

            assert!(initialized(c, &service("PublicService")));
            assert!(initialized(c, "private_public_alias"));
        });
    });
}

#[test]
fn testDecoratedServicesAreInitializedAfterTheDecoratorIsCreated() {
    run("decorated", |case| {
        boot(case);

        container(case, |c| {
            let object = private_service();
            c.set("decorated", object.clone()).unwrap();

            assert!(initialized(c, "decorator.inner"));
            assert!(!initialized(c, "decorated"));
            assert!(!initialized(c, "decorator"));
            assert_same(&object, &property(&get(c, "decorated"), "inner"));
            assert!(initialized(c, "decorated"));
            assert!(initialized(c, "decorator"));
        });
    });
}

#[test]
fn testNonSharedServicesAreNotInitialized() {
    run("non_shared", |case| {
        boot(case);

        container(case, |c| {
            assert!(!initialized(c, "non_shared_service"));
            get(c, "non_shared_service");
            assert!(!initialized(c, "non_shared_service"));
        });
    });
}

#[test]
fn testSetDecoratedService() {
    run("set_decorated", |case| {
        boot(case);

        container(case, |c| {
            let object = private_service();
            c.set("decorated", object.clone()).unwrap();
            assert_same(&object, &property(&get(c, "decorated"), "inner"));
        });
    });
}

/// `#[TestWith(['non_shared_service'])]`, `#[TestWith(['non_shared_alias'])]`.
#[test]
fn testSetNonSharedService() {
    for service_id in ["non_shared_service", "non_shared_alias"] {
        run(&format!("set_non_shared_{service_id}"), |case| {
            boot(case);

            container(case, |c| {
                let service1 = std_class();
                let service2 = std_class();
                let stack = std::sync::Mutex::new(vec![service1.clone(), service2.clone()]);
                c.set(
                    service_id,
                    symfony_dependency_injection::closure::Closure::object(move |_| {
                        // array_pop($services)
                        Ok(stack
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .pop()
                            .unwrap_or_default())
                    }),
                )
                .unwrap();

                let public = get(c, &service("PublicService"));
                assert_same(&service2, &property(&public, "nonSharedService"));
                assert_same(&service1, &property(&public, "nonSharedAlias"));
            });
        });
    }
}

#[test]
fn testThrowsExceptionWhenNonSharedServiceIsReplacedByNonCallable() {
    run("non_callable", |case| {
        boot(case);

        container(case, |c| {
            let error = c
                .set("non_shared_service", std_class())
                .expect_err("an InvalidArgumentException");
            assert_eq!(DI_INVALID_ARGUMENT, error.class());
            assert_eq!(
                "The \"non_shared_service\" service is non-shared and must be replaced by a closure that should act as a factory.",
                error.message()
            );
        });
    });
}

#[test]
fn testBootKernel() {
    run("boot_kernel", boot);
}

/// Runs after `testBootKernel` and its `tearDown()`.
#[test]
fn testKernelIsNotInitialized() {
    run("kernel_not_initialized", |case| {
        boot(case);
        case.tear_down().expect("tearDown");

        assert_eq!(None, case.class());
        assert!(case.kernel().is_none());
        assert!(!case.booted());
    });
}

/// The ids of the services a booted container holds, public then
/// private, over the ids of `ids`.
fn booted(container: &dyn ContainerInterface, ids: &[String]) -> (Vec<String>, Vec<String>) {
    let protected = container.as_container().expect("a Container");
    let mut services: Vec<String> = ids
        .iter()
        .filter(|id| container.initialized(id))
        .cloned()
        .collect();
    services.sort();
    let mut privates: Vec<String> = ids
        .iter()
        .filter(|id| protected.has_private(id))
        .cloned()
        .collect();
    privates.sort();
    (services, privates)
}

/// Each recorded kernel (the two root configs, and `config.yml` with
/// debug) boots as PHP's does: its container holds
/// the services PHP's holds (as sets: PHP's order of creation is not
/// compared), has `test.service_container` when PHP's has, and its class
/// is `getContainerClass()`'s, which ends with 16 hexadecimal digits of
/// the root config's path's MD5 (the path differs here).
#[test]
fn the_booted_containers_hold_the_services_php_holds() {
    for (key, root_config, environment, debug) in [
        (
            "config.yml",
            "config.yml",
            "fbtestservicecontainertesttestservicecontainer",
            false,
        ),
        (
            "test_disabled.yml",
            "test_disabled.yml",
            "test_disabled",
            false,
        ),
        (
            "config.yml debug",
            "config.yml",
            "fbkerneltestcasefreshcachetesttestservicecontainer",
            true,
        ),
    ] {
        let name = format!("recorded_{}", key.replace(['.', ' '], "_"));
        run(&name, |case| {
            let kernel = case
                .boot_kernel(&php_array![
                    "test_case" => "TestServiceContainer",
                    "root_config" => root_config,
                    "environment" => environment,
                    "debug" => debug,
                ])
                .expect("bootKernel");
            let recorded = &DATA["kernels"][key];
            let container = kernel.get_container().expect("getContainer");

            let ids_of = |name: &str| -> Vec<String> {
                let mut list: Vec<String> = recorded["booted"][name]
                    .as_array()
                    .expect("booted")
                    .iter()
                    .map(|id| id.as_str().expect("an id").to_owned())
                    .collect();
                list.sort();
                list
            };
            let protected = container.as_container().expect("a Container");
            let mut ids = protected.get_service_ids();
            ids.extend(protected.get_removed_ids());
            ids.extend(ids_of("services"));
            ids.extend(ids_of("privates"));
            ids.sort();
            ids.dedup();
            let (services, privates) = booted(container.as_ref(), &ids);
            // FrameworkBundle::boot() gets PHP's
            // `debug.error_handler_configurator`, the port's does not (it
            // has no ErrorHandler to configure).
            let expected: Vec<String> = ids_of("services")
                .into_iter()
                .filter(|id| id != "debug.error_handler_configurator")
                .collect();
            assert_eq!(expected, services, "{key}");
            assert_eq!(ids_of("privates"), privates, "{key}");
            assert_eq!(
                recorded["has_test_service_container"].as_bool(),
                Some(container.has("test.service_container")),
                "{key}"
            );

            let class = container
                .get_parameter("kernel.container_class")
                .expect("kernel.container_class");
            let class = class
                .to_php_string()
                .expect("a string")
                .to_string_lossy()
                .into_owned();
            let expected = recorded["container_class"]
                .as_str()
                .expect("container_class");
            let prefix = &expected[..expected.len() - 16];
            assert!(class.starts_with(prefix), "{class}");
            assert_eq!(expected.len(), class.len(), "{class}");
            assert!(
                class[prefix.len()..].bytes().all(|b| b.is_ascii_hexdigit()),
                "{class}"
            );
            assert!(prefix.starts_with(&APP_KERNEL.replace('\\', "_")));
        });
    }
}
