//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\CachePoolDeleteCommandTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Command/CachePoolDeleteCommandTest.php

use std::sync::Arc;

use php_value::{Value, php_array};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_framework_bundle::command::cache_pool_delete_command::CachePoolDeleteCommand;
use symfony_http_kernel::cache_clearer::Psr6CacheClearer;

use crate::command_mocks::{MockKernel, MockPool};

const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";

/// `getCommandTester($kernel, $cachePool)`.
fn get_command_tester(kernel: &Arc<MockKernel>, cache_pool: &Arc<MockPool>) -> CommandTester {
    let mut application = kernel.application();
    application
        .add_command(
            CachePoolDeleteCommand::command(
                Arc::new(Psr6CacheClearer::new(
                    php_array!["foo" => cache_pool.value()],
                )),
                None,
            )
            .unwrap(),
        )
        .unwrap();

    CommandTester::new(application.find("cache:pool:delete").unwrap())
}

#[test]
fn testCommandWithValidKey() {
    let cache_pool = MockPool::new(
        CACHE_ITEM_POOL_INTERFACE,
        vec![
            ("hasItem", Value::Bool(true)),
            ("deleteItem", Value::Bool(true)),
        ],
    );

    let kernel = MockKernel::new();
    let mut tester = get_command_tester(&kernel, &cache_pool);
    tester
        .execute(
            php_array!["pool" => "foo", "key" => "bar"],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert!(
        tester
            .get_display(false)
            .unwrap()
            .contains("[OK] Cache item \"bar\" was successfully deleted.")
    );
    assert_eq!(vec![vec![Value::from("bar")]], cache_pool.calls("hasItem"));
    assert_eq!(
        vec![vec![Value::from("bar")]],
        cache_pool.calls("deleteItem")
    );
    assert_eq!(1, kernel.get_bundles_calls());
}

#[test]
fn testCommandWithInValidKey() {
    let cache_pool = MockPool::new(
        CACHE_ITEM_POOL_INTERFACE,
        vec![("hasItem", Value::Bool(false))],
    );

    let kernel = MockKernel::new();
    let mut tester = get_command_tester(&kernel, &cache_pool);
    tester
        .execute(
            php_array!["pool" => "foo", "key" => "bar"],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert!(
        tester
            .get_display(false)
            .unwrap()
            .contains("[NOTE] Cache item \"bar\" does not exist in cache pool \"foo\".")
    );
    assert_eq!(vec![vec![Value::from("bar")]], cache_pool.calls("hasItem"));
    assert_eq!(0, cache_pool.calls("deleteItem").len());
    assert_eq!(1, kernel.get_bundles_calls());
}

#[test]
fn testCommandDeleteFailed() {
    let cache_pool = MockPool::new(
        CACHE_ITEM_POOL_INTERFACE,
        vec![
            ("hasItem", Value::Bool(true)),
            ("deleteItem", Value::Bool(false)),
        ],
    );

    let kernel = MockKernel::new();
    let mut tester = get_command_tester(&kernel, &cache_pool);
    let error = tester
        .execute(
            php_array!["pool" => "foo", "key" => "bar"],
            ExecuteOptions::default(),
        )
        .unwrap_err();

    assert!(
        error
            .message()
            .contains("Cache item \"bar\" could not be deleted.")
    );
    assert_eq!(1, cache_pool.calls("hasItem").len());
    assert_eq!(1, cache_pool.calls("deleteItem").len());
}

/// `provideCompletionSuggestions()`.
fn provide_completion_suggestions() -> Vec<(&'static str, Vec<&'static str>, Vec<&'static str>)> {
    vec![("pool_name", vec!["f"], vec!["foo"])]
}

#[test]
fn testComplete() {
    for (name, input, expected_suggestions) in provide_completion_suggestions() {
        let kernel = MockKernel::new();
        let mut application = kernel.application();
        let pool = MockPool::new(CACHE_ITEM_POOL_INTERFACE, Vec::new());
        application
            .add_command(
                CachePoolDeleteCommand::command(
                    Arc::new(Psr6CacheClearer::new(php_array!["foo" => pool.value()])),
                    Some(vec!["foo".to_owned()]),
                )
                .unwrap(),
            )
            .unwrap();
        let tester = CommandCompletionTester::new(application.get("cache:pool:delete").unwrap());

        let suggestions = tester.complete(&input).unwrap();

        assert_eq!(expected_suggestions, suggestions, "{name}");
    }
}
