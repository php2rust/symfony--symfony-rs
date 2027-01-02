//! Port of Symfony\Component\Cache\Tests\Command\CachePruneCommandTest.php.
//!
//! Upstream: symfony/cache Tests/Command/CachePruneCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::ArrayAdapter;
use php2rs_rustfony_cache::array_adapter::ArrayAdapterObject;
use php2rs_rustfony_cache::command::cache_pool_prune_command::CachePoolPruneCommand;
use symfony_console::application::Application;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;

use super::mock_pool::MockPool;

const PRUNEABLE_INTERFACE: &str = "Symfony\\Component\\Cache\\PruneableInterface";

/// `new RewindableGenerator(fn () => yield ...$pools, count($pools))`.
fn generator(pools: &[(&str, &Arc<MockPool>)]) -> Value {
    let pairs = pools
        .iter()
        .map(|(name, pool)| (Value::from(*name), pool.value()))
        .collect();
    Value::new_object(RewindableGenerator::from_pairs(pairs))
}

/// `getPruneableInterfaceMock()`: `prune()` returns the mock's default,
/// `false`.
fn get_pruneable_interface_mock() -> Arc<MockPool> {
    MockPool::new(PRUNEABLE_INTERFACE, vec![("prune", Value::Bool(false))])
}

/// `getCommandTester($generator)`.
fn get_command_tester(generator: Value) -> CommandTester {
    let mut application = Application::default();
    application
        .add_command(CachePoolPruneCommand::command(generator).unwrap())
        .unwrap();

    CommandTester::new(application.find("cache:pool:prune").unwrap())
}

#[test]
fn testCommandWithPools() {
    let foo = get_pruneable_interface_mock();
    let bar = get_pruneable_interface_mock();
    let mut tester = get_command_tester(generator(&[("foo_pool", &foo), ("bar_pool", &bar)]));
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Pruning cache pool: foo_pool"));
    assert!(display.contains("Pruning cache pool: bar_pool"));
    assert_ne!(0, foo.calls("prune").len());
    assert_ne!(0, bar.calls("prune").len());
}

#[test]
fn testCommandWithNoPools() {
    let mut tester = get_command_tester(generator(&[]));
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();
}

#[test]
fn testCommandFailsOnPruneError() {
    let failed_pool = MockPool::new(PRUNEABLE_INTERFACE, vec![("prune", Value::Bool(false))]);

    let mut tester = get_command_tester(generator(&[("failed_pool", &failed_pool)]));
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, tester.get_status_code().unwrap());
    assert!(
        tester
            .get_display(false)
            .unwrap()
            .contains("[ERROR] Cache pool \"failed_pool\" could not be pruned.")
    );
    assert_eq!(1, failed_pool.calls("prune").len());
}

#[test]
fn testCommandContinuesOnFailure() {
    let failed_pool = MockPool::new(PRUNEABLE_INTERFACE, vec![("prune", Value::Bool(false))]);
    let success_pool = MockPool::new(PRUNEABLE_INTERFACE, vec![("prune", Value::Bool(true))]);

    let mut tester = get_command_tester(generator(&[
        ("failed_pool", &failed_pool),
        ("success_pool", &success_pool),
    ]));
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, tester.get_status_code().unwrap());
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("[ERROR] Cache pool \"failed_pool\" could not be pruned."));
    assert!(display.contains("Pruning cache pool: success_pool"));
    assert_eq!(1, failed_pool.calls("prune").len());
    assert_eq!(1, success_pool.calls("prune").len());
}

#[test]
fn testCommandSkipsPoolsThatCannotBePruned() {
    let pool = Value::new_object(ArrayAdapterObject(ArrayAdapter::new()));
    let pools = RewindableGenerator::from_pairs(vec![(Value::from("array_pool"), pool)]);
    let mut tester = get_command_tester(Value::new_object(pools));
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    assert!(!tester.get_display(false).unwrap().contains("array_pool"));
}
