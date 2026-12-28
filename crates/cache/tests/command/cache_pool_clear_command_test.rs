//! Port of Symfony\Component\Cache\Tests\Command\CachePoolClearCommandTest.php.
//!
//! The container mock whose `get('foo')` returns the pool is a container
//! with the pool set as `foo`.
//!
//! Upstream: symfony/cache Tests/Command/CachePoolClearCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_cache::array_adapter::{ArrayAdapter, ArrayAdapterObject};
use php2rs_rustfony_cache::command::cache_pool_clear_command::CachePoolClearCommand;
use symfony_console::application::Application;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::container::Container;
use symfony_http_kernel::cache_clearer::Psr6CacheClearer;

use super::mock_pool::MockPool;

const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";

/// `provideCompletionSuggestions()`.
fn provide_completion_suggestions() -> Vec<(&'static str, Vec<&'static str>, Vec<&'static str>)> {
    vec![("pool_name", vec!["f"], vec!["foo"])]
}

#[test]
fn testComplete() {
    for (name, input, expected_suggestions) in provide_completion_suggestions() {
        let mut application = Application::default();
        let pool = Value::new_object(ArrayAdapterObject(ArrayAdapter::default()));
        application
            .add_command(
                CachePoolClearCommand::command(
                    Box::new(|| Ok(Container::new(None))),
                    Arc::new(Psr6CacheClearer::new(php_array!["foo" => pool])),
                    Some(vec!["foo".to_owned()]),
                )
                .unwrap(),
            )
            .unwrap();
        let tester = CommandCompletionTester::new(application.get("cache:pool:clear").unwrap());

        let suggestions = tester.complete(&input).unwrap();

        assert_eq!(expected_suggestions, suggestions, "{name}");
    }
}

#[test]
fn testTheWarningNamesThePoolThatCouldNotBeCleared() {
    let pool = MockPool::new(
        CACHE_ITEM_POOL_INTERFACE,
        vec![("clear", Value::Bool(false))],
    );

    let container = Container::new(None);
    container.set("foo", Some(pool.value())).unwrap();

    let mut application = Application::default();
    application
        .add_command(
            CachePoolClearCommand::command(
                Box::new(move || Ok(container.clone() as _)),
                Arc::new(Psr6CacheClearer::new(PhpArray::new())),
                None,
            )
            .unwrap(),
        )
        .unwrap();

    let mut tester = CommandTester::new(application.find("cache:pool:clear").unwrap());
    tester
        .execute(
            php_array!["pools" => php_array!["foo"]],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, tester.get_status_code().unwrap());
    assert!(
        tester
            .get_display(false)
            .unwrap()
            .contains("Cache pool \"foo\" could not be cleared.")
    );
    assert_eq!(1, pool.calls("clear").len());
}
