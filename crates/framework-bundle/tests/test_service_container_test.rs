//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\TestServiceContainerTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `TestServiceContainer` test case (`functional_app`). Upstream's
//! `#[Depends('testBootKernel')]` test reads the state `tearDown()`
//! leaves: here it runs `testBootKernel` and `tearDown()` first.
//!
//! The booted containers are also compared with PHP's
//! (`data/functional/TestServiceContainer.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/TestServiceContainerTest.php

use php2rs_compatibility_tools::value::value::same_object;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::kernel_browser::{BrowserContainer, KernelBrowserMethods};
use php2rs_rustfony_framework_bundle::test::{SharedClient, TestContainer, WebTestCase};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::service_object::{ServiceObject, call_method};
use symfony_dependency_injection::services_resetter::ServicesResetter;

use super::functional_app::{
    APP_KERNEL, AbstractWebTestCase, SERVICES, booted, data, with_test_case,
};
use super::functional_client::{client_of, request};
use super::functional_controllers::{TestStateService, test_state_program};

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
    php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new())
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

/// `$service->getRecords()` of each service of `getKeptState($id)`.
fn kept_records(container: &TestContainer, id: &str) -> Vec<Vec<String>> {
    container
        .get_kept_state(id)
        .iter()
        .map(|kept| TestStateService::of(kept).get_records())
        .collect()
}

/// `$container->get($id)->record($record)`.
fn record(container: &TestContainer, id: &str, record: &str) {
    TestStateService::of(&get(container, id)).record(record);
}

/// `$container->get($id)->getRecords()`.
fn records(container: &TestContainer, id: &str) -> Vec<String> {
    TestStateService::of(&get(container, id)).get_records()
}

/// `$container->get('services_resetter')->reset()`.
fn reset_services(container: &TestContainer) {
    call_method(&get(container, "services_resetter"), "reset", &[]).expect("reset");
}

const KEPT: &str = "test_state.kept";

#[test]
fn testServicesTaggedToKeepTheirStateAreCopiedBeforeEachReset() {
    run("kept_before_each_reset", |case| {
        boot(case);

        container(case, |c| {
            record(c, KEPT, "foo");

            reset_services(c);
            record(c, KEPT, "bar");
            reset_services(c);
            record(c, KEPT, "baz");

            assert_eq!(vec![vec!["foo"], vec!["bar"]], kept_records(c, KEPT));
            assert_eq!(vec!["baz"], records(c, KEPT));
        });
    });
}

#[test]
fn testServicesTaggedToKeepTheirStateAreNotInstantiatedToBeCopied() {
    run("kept_not_instantiated", |case| {
        boot(case);

        container(case, |c| {
            let id = "test_state.kept_but_unused";
            reset_services(c);

            assert_eq!(0, c.get_kept_state(id).len());
            assert!(!initialized(c, id));

            record(c, id, "foo");
            reset_services(c);

            assert_eq!(vec![vec!["foo"]], kept_records(c, id));
        });
    });
}

#[test]
fn testTheResetterStillListsTheCachePoolsWhenTheStateIsKept() {
    run("resetter_lists_pools", |case| {
        case.boot_kernel(&php_array![
            "test_case" => "Mailer",
            "root_config" => "config.yml",
            "debug" => true,
        ])
        .expect("bootKernel");

        let ids = container(case, |c| {
            symfony_dependency_injection::object::downcast::<ServicesResetter>(&get(
                c,
                "services_resetter",
            ))
            .expect("a ServicesResetter")
            .reset_ids()
        });
        assert_eq!(
            Some("test.service_container"),
            ids.first().map(String::as_str)
        );
        assert!(
            ids.iter().any(|id| id == "cache.app.recorder_inner"),
            "{ids:?}"
        );
    });
}

/// `static::createClient(['test_case' => 'TestServiceContainer'])`, whose
/// kernels have `TestStateController`.
fn test_state_client(case: &Case) -> SharedClient {
    symfony_http_kernel::program::declare(test_state_program());
    client_of(case, "TestServiceContainer")
}

/// `$client->getContainer()`, as the `TestContainer` it is.
fn client_container<R>(client: &SharedClient, f: impl FnOnce(&TestContainer) -> R) -> R {
    let value = client
        .with(KernelBrowserMethods::get_container)
        .expect("getContainer");
    match &value {
        BrowserContainer::Test(value) => {
            f(TestContainer::from_value(value).expect("a TestContainer"))
        }
        BrowserContainer::Kernel(_) => panic!("a TestContainer expected"),
    }
}

/// `$client->request('GET', '/test_state/'.$record)` for each record.
fn request_records(client: &SharedClient, records: &[&str]) {
    for record in records {
        assert_eq!(
            200,
            request(client, "GET", &format!("/test_state/{record}")).0
        );
    }
}

#[test]
fn testServicesTaggedToKeepTheirStateAreCopiedBeforeTheClientRebootsTheKernel() {
    run("kept_before_reboot", |case| {
        let client = test_state_client(case);
        request_records(&client, &["foo", "bar", "baz"]);

        client_container(&client, |c| {
            assert_eq!(vec![vec!["foo"], vec!["bar"]], kept_records(c, KEPT));
            assert_eq!(vec!["baz"], records(c, KEPT));
        });
    });
}

#[test]
fn testServicesTaggedToKeepTheirStateAreCopiedBeforeTheClientResetsTheKernel() {
    run("kept_before_client_reset", |case| {
        let client = test_state_client(case);
        client.with_mut(KernelBrowserMethods::disable_reboot);
        request_records(&client, &["foo", "bar"]);

        client_container(&client, |c| {
            assert_eq!(vec![vec!["foo"]], kept_records(c, KEPT));
            assert_eq!(vec!["bar"], records(c, KEPT));
        });
    });
}

#[test]
fn testStateAddedAfterBootingBetweenRequestsIsKept() {
    for reboot in [false, true] {
        run(&format!("kept_between_requests_{reboot}"), |case| {
            let client = test_state_client(case);
            if !reboot {
                client.with_mut(KernelBrowserMethods::disable_reboot);
            }

            request_records(&client, &["foo"]);
            client
                .with(KernelBrowserMethods::get_kernel)
                .boot()
                .expect("boot");
            client_container(&client, |c| record(c, KEPT, "between"));
            request_records(&client, &["bar"]);

            let mut all = client_container(&client, |c| kept_records(c, KEPT)).concat();
            all.extend(client_container(&client, |c| records(c, KEPT)));

            assert_eq!(vec!["foo", "between", "bar"], all, "reboot: {reboot}");
        });
    }
}

#[test]
fn testServicesTaggedWithAMethodAreCalledWhenTheKernelIsShutDown() {
    run("method_on_shutdown", |case| {
        boot(case);
        // the kernel that warmed the cache up was shut down, too: PHP's
        // cache is warm at this point
        TestStateService::reset_clear_count();

        assert_eq!(0, TestStateService::clear_count());

        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        assert_eq!(1, TestStateService::clear_count());
    });
}

#[test]
fn testServicesTaggedWithAMethodAreCalledWhenTheKernelIsShutDownAfterAContainerReset() {
    run("method_after_reset", |case| {
        boot(case);
        // the kernel that warmed the cache up was shut down, too: PHP's
        // cache is warm at this point
        TestStateService::reset_clear_count();
        let kernel = case.kernel().expect("static::$kernel");
        let kernel_container = kernel.get_container().expect("getContainer");
        kernel_container
            .as_container()
            .expect("a Container")
            .reset();

        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        assert_eq!(1, TestStateService::clear_count());
    });
}

#[test]
fn testTestStateIsIgnoredIfTestConfigIsDisabled() {
    run("ignored_if_disabled", |case| {
        TestStateService::reset_clear_count();
        case.boot_kernel(&php_array![
            "test_case" => "TestServiceContainer",
            "root_config" => "test_disabled.yml",
            "environment" => "test_disabled",
        ])
        .expect("bootKernel");
        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        assert_eq!(0, TestStateService::clear_count());
    });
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
            let recorded = &data("TestServiceContainer").expect("recorded")["kernels"][key];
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
