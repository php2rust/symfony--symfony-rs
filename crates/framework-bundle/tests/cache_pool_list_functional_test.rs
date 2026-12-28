//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\CachePoolListCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `CachePools`
//! test case (`functional_app`). The runs are not recorded (the
//! recorder's PHP has no intl for the table), so the tests check what
//! upstream's check; the booted kernel is compared with PHP's.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/CachePoolListCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_framework_bundle::console::Application;
use symfony_cache::command::cache_pool_list_command::CachePoolListCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::functional_app::{Case, booted, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\CachePoolListCommandTest";

/// `setUp()`: `static::bootKernel(['test_case' => 'CachePools',
/// 'root_config' => 'config.yml'])`.
fn set_up(case: &Case) {
    case.boot_kernel(&php_array!["test_case" => "CachePools", "root_config" => "config.yml"])
        .expect("bootKernel");
}

/// `createCommandTester($poolNames)`.
fn create_command_tester(case: &Case, pool_names: &[&str]) -> CommandTester {
    let kernel = case.kernel().expect("static::$kernel");
    let mut application = Application::new(kernel).expect("new Application");
    application
        .add_command(
            CachePoolListCommand::command(pool_names.iter().map(|&n| n.to_owned()).collect())
                .expect("new CachePoolListCommand"),
        )
        .expect("addCommand");

    CommandTester::new(application.find("cache:pool:list").expect("find"))
}

#[test]
fn testListPools() {
    with_test_case(CLASS, "testListPools", |case| {
        set_up(case);
        let mut tester = create_command_tester(case, &["cache.app", "cache.system"]);
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .expect("execute");

        assert_eq!(
            0,
            tester.get_status_code().expect("status"),
            "cache:pool:list exits with 0 in case of success"
        );
        let display = tester.get_display(false).expect("display");
        assert!(display.contains("cache.app"));
        assert!(display.contains("cache.system"));
    });
}

#[test]
fn testEmptyList() {
    with_test_case(CLASS, "testEmptyList", |case| {
        set_up(case);
        let mut tester = create_command_tester(case, &[]);
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .expect("execute");

        assert_eq!(
            0,
            tester.get_status_code().expect("status"),
            "cache:pool:list exits with 0 in case of success"
        );
    });
}

/// The booted container holds the services PHP's holds (but
/// `debug.error_handler_configurator`, which the port does not create).
#[test]
fn the_booted_container_holds_the_services_php_holds() {
    for test_case in ["CachePools", "CachePoolClear"] {
        let recorded = &data(test_case).expect("recorded")["kernels"]["config.yml"];
        with_test_case(CLASS, &format!("recorded-{test_case}"), |case| {
            let kernel = case
                .boot_kernel(&php_array!["test_case" => test_case, "root_config" => "config.yml"])
                .expect("bootKernel");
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
            let expected: Vec<String> = ids_of("services")
                .into_iter()
                .filter(|id| id != "debug.error_handler_configurator")
                .collect();
            assert_eq!(expected, services, "{test_case}");
            assert_eq!(ids_of("privates"), privates, "{test_case}");
        });
    }
}
