//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\CachePoolClearCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `CachePoolClear` test case (`functional_app`); `static::getContainer()`
//! is its test container. `testClearFailed` turns the pool's files into
//! directories, as upstream does, through the pool's directory (which
//! upstream reads by reflection).
//!
//! The runs are also compared with PHP's
//! (`data/functional/CachePoolClear.json`: each run's status code and
//! display, or its exception).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/CachePoolClearCommandTest.php

use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::console::Application;
use psr_cache::{CacheItemInterface as _, CacheItemPoolInterface as _};
use symfony_cache::command::cache_pool_clear_command::CachePoolClearCommand;
use symfony_cache::filesystem_adapter::FilesystemAdapterObject;
use symfony_console::exception::ConsoleError;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_http_kernel::cache_clearer::Psr6CacheClearer;
use symfony_http_kernel::services::arc_of;

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\CachePoolClearCommandTest";

/// `setUp()`: `static::bootKernel(['test_case' => 'CachePoolClear',
/// 'root_config' => 'config.yml'])`.
fn set_up(case: &Case) {
    case.boot_kernel(&php_array!["test_case" => "CachePoolClear", "root_config" => "config.yml"])
        .expect("bootKernel");
}

/// `static::getContainer()->get($id)`.
fn service(case: &Case, id: &str) -> Value {
    case.with_test_container(|container| container.get(id, InvalidBehavior::Exception))
        .expect("getContainer")
        .expect(id)
}

/// `createCommandTester($poolNames)`.
fn create_command_tester(case: &Case, pool_names: Option<&[&str]>) -> CommandTester {
    let kernel = case.kernel().expect("static::$kernel");
    let mut application = Application::new(kernel).expect("new Application");
    let clearer = arc_of::<Psr6CacheClearer>(&service(case, "cache.global_clearer"))
        .expect("a Psr6CacheClearer");
    // `static fn () => static::$kernel->getContainer()`
    let container_kernel = case.kernel().expect("static::$kernel");
    let get_container = Box::new(move || {
        container_kernel
            .get_container()
            .map(|container| container as Arc<dyn ContainerInterface>)
            .map_err(|error| {
                ConsoleError::thrown_at(&error.class(), &error.message(), 0, None, None)
            })
    });
    application
        .add_command(
            CachePoolClearCommand::command(
                get_container,
                clearer,
                pool_names.map(|names| names.iter().map(|&n| n.to_owned()).collect()),
            )
            .expect("new CachePoolClearCommand"),
        )
        .expect("addCommand");

    CommandTester::new(application.find("cache:pool:clear").expect("find"))
}

fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

/// A test of the class: `setUp()`, then `test`.
fn test<R>(name: &str, test: impl FnOnce(&Case) -> R) -> Option<R> {
    with_test_case(CLASS, name, |case| {
        set_up(case);
        test(case)
    })
}

/// One run: the status code and the display, or the exception.
fn run(
    case: &Case,
    pool_names: Option<&[&str]>,
    input: PhpArray,
) -> Result<(i64, String), ConsoleError> {
    let mut tester = create_command_tester(case, pool_names);
    tester.execute(input, undecorated())?;
    Ok((tester.get_status_code()?, tester.get_display(false)?))
}

/// `assertCommandIsSuccessful()`, then the display.
fn successful(result: Result<(i64, String), ConsoleError>) -> String {
    let (status, display) = result.expect("execute");
    assert_eq!(
        0, status,
        "cache:pool:clear exits with 0 in case of success"
    );
    display
}

#[test]
fn testClearPrivatePool() {
    test("testClearPrivatePool", |case| {
        let display = successful(run(
            case,
            None,
            php_array!["pools" => php_array!["cache.private_pool"]],
        ));
        assert!(display.contains("Clearing cache pool: cache.private_pool"));
        assert!(display.contains("[OK] Cache was successfully cleared."));
    });
}

#[test]
fn testClearPublicPool() {
    test("testClearPublicPool", |case| {
        let display = successful(run(
            case,
            None,
            php_array!["pools" => php_array!["cache.public_pool"]],
        ));
        assert!(display.contains("Clearing cache pool: cache.public_pool"));
        assert!(display.contains("[OK] Cache was successfully cleared."));
    });
}

#[test]
fn testClearPoolWithCustomClearer() {
    test("testClearPoolWithCustomClearer", |case| {
        let display = successful(run(
            case,
            None,
            php_array!["pools" => php_array!["cache.pool_with_clearer"]],
        ));
        assert!(display.contains("Clearing cache pool: cache.pool_with_clearer"));
        assert!(display.contains("[OK] Cache was successfully cleared."));
    });
}

#[test]
fn testCallClearer() {
    test("testCallClearer", |case| {
        let display = successful(run(
            case,
            None,
            php_array!["pools" => php_array!["cache.app_clearer"]],
        ));
        assert!(display.contains("Calling cache clearer: cache.app_clearer"));
        assert!(display.contains("[OK] Cache was successfully cleared."));
    });
}

#[test]
fn testClearUnexistingPool() {
    test("testClearUnexistingPool", |case| {
        let error = run(
            case,
            None,
            php_array!["pools" => php_array!["unknown_pool"]],
        )
        .unwrap_err();
        assert_eq!(
            "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
            error.class()
        );
        assert!(
            error
                .message()
                .contains("You have requested a non-existent service \"unknown_pool\"")
        );
    });
}

#[test]
fn testClearAll() {
    test("testClearAll", |case| {
        let display = successful(run(
            case,
            Some(&["cache.app_clearer"]),
            php_array!["--all" => true],
        ));
        assert!(display.contains("Clearing all cache pools..."));
        assert!(display.contains("Calling cache clearer: cache.app_clearer"));
        assert!(display.contains("[OK] Cache was successfully cleared."));
    });
}

#[test]
fn testClearWithoutPoolNames() {
    test("testClearWithoutPoolNames", |case| {
        let error = run(case, None, php_array!["--all" => true]).unwrap_err();
        assert!(matches!(error, ConsoleError::InvalidArgument(_)));
        assert!(error.message().contains(
            "Could not clear all cache pools, try specifying a specific pool or cache clearer."
        ));
    });
}

#[test]
fn testClearNoOptions() {
    test("testClearNoOptions", |case| {
        let error = run(case, None, PhpArray::new()).unwrap_err();
        assert!(matches!(error, ConsoleError::InvalidArgument(_)));
        assert!(error.message().contains(
            "Either specify at least one pool name, or provide the --all option to clear all pools."
        ));
    });
}

/// `new \RecursiveIteratorIterator(new \RecursiveDirectoryIterator($dir))`'s
/// files.
fn files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read_dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn testClearFailed() {
    test("testClearFailed", |case| {
        let mut tester = create_command_tester(case, None);
        let pool = service(case, "cache.public_pool");
        let pool = pool
            .as_object()
            .and_then(|o| o.downcast_ref::<FilesystemAdapterObject>())
            .map(|p| Arc::clone(&p.0))
            .expect("a FilesystemAdapter");
        let mut item = pool.get_item(b"foo").expect("getItem");
        item.set(Value::from("baz"));
        assert!(pool.save(&item));
        let pool_dir = String::from_utf8_lossy(pool.backend().directory()).into_owned();

        let mut entries = Vec::new();
        files(Path::new(&pool_dir), &mut entries);
        for entry in entries {
            // converts files into dir to make adapter fail
            std::fs::remove_file(&entry).expect("unlink");
            std::fs::create_dir(&entry).expect("mkdir");
        }

        tester
            .execute(
                php_array!["pools" => php_array!["cache.public_pool"]],
                ExecuteOptions::default(),
            )
            .expect("execute");

        assert_eq!(
            1,
            tester.get_status_code().expect("status"),
            "cache:pool:clear exits with 1 in case of error"
        );
        let display = tester.get_display(false).expect("display");
        assert!(!display.contains("[OK] Cache was successfully cleared."));
        assert!(
            display.contains("[WARNING] Cache pool \"cache.public_pool\" could not be cleared.")
        );
    });
}

#[test]
fn testExcludedPool() {
    test("testExcludedPool", |case| {
        let display = successful(run(
            case,
            Some(&["cache.app_clearer"]),
            php_array!["--all" => true, "--exclude" => php_array!["cache.app_clearer"]],
        ));
        assert!(!display.contains("Clearing all cache pools..."));
        assert!(!display.contains("Calling cache clearer: cache.app_clearer"));
        assert!(display.contains("[OK] Cache was successfully cleared."));
    });
}

/// The recorder's runs, in its order: the command's pool names and the
/// input.
fn recorded_runs() -> Vec<(Option<&'static [&'static str]>, PhpArray)> {
    vec![
        (
            None,
            php_array!["pools" => php_array!["cache.private_pool"]],
        ),
        (None, php_array!["pools" => php_array!["cache.public_pool"]]),
        (
            None,
            php_array!["pools" => php_array!["cache.pool_with_clearer"]],
        ),
        (None, php_array!["pools" => php_array!["cache.app_clearer"]]),
        (None, php_array!["pools" => php_array!["unknown_pool"]]),
        (Some(&["cache.app_clearer"]), php_array!["--all" => true]),
        (None, php_array!["--all" => true]),
        (None, PhpArray::new()),
        (
            Some(&["cache.app_clearer"]),
            php_array!["--all" => true, "--exclude" => php_array!["cache.app_clearer"]],
        ),
    ]
}

/// Each run gives PHP's status code and display, or PHP's exception.
#[test]
fn the_runs_are_php_s() {
    let recorded =
        data("CachePoolClear").expect("recorded")["kernels"]["config.yml"]["commands"]["clear"]
            .as_array()
            .expect("runs")
            .clone();
    test("recorded", |case| {
        assert_eq!(recorded.len(), recorded_runs().len());
        for ((pool_names, input), expected) in recorded_runs().into_iter().zip(recorded) {
            let actual = match run(case, pool_names, input) {
                Ok((status, display)) => serde_json::json!({"status": status, "display": display}),
                Err(e) => serde_json::json!({"exception": [e.class(), e.message()]}),
            };
            assert_eq!(expected, actual);
        }
    });
}
