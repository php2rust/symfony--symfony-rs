//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\CachePoolInvalidateTagsCommandTest.php.
//!
//! The `\stdClass` pool is a mock of no interface.
//!
//! Upstream: symfony/framework-bundle Tests/Command/CachePoolInvalidateTagsCommandTest.php

use std::sync::Arc;

use php_value::{Value, php_array};
use symfony_console::command::command::Command;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_framework_bundle::command::cache_pool_invalidate_tags_command::CachePoolInvalidateTagsCommand;

use crate::command_mocks::MockPool;

const TAG_AWARE_CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\TagAwareCacheInterface";

/// `Command::SUCCESS`.
const SUCCESS: i64 = 0;

/// `Command::FAILURE`.
const FAILURE: i64 = 1;

/// `createCommand($services)`: a locator of closures returning each
/// service.
fn create_command(services: Vec<(&str, Value)>) -> Command {
    let locator = ServiceLocator::new(
        services
            .into_iter()
            .map(|(id, service)| {
                (
                    id.to_owned(),
                    LocatorEntry::new(move |_: &ServiceLocator| Ok(service.clone())),
                )
            })
            .collect(),
    );
    CachePoolInvalidateTagsCommand::command(Arc::new(locator)).unwrap()
}

fn tags_to_invalidate() -> Value {
    Value::Array(php_array!["tag1", "tag2"])
}

fn pool(returns: bool) -> Arc<MockPool> {
    MockPool::new(
        TAG_AWARE_CACHE_INTERFACE,
        vec![("invalidateTags", Value::Bool(returns))],
    )
}

#[test]
fn testComplete() {
    let tester = CommandCompletionTester::new(create_command(vec![
        ("foo", Value::Null),
        ("bar", Value::Null),
    ]));

    let suggestions = tester.complete(&["--pool="]).unwrap();

    assert_eq!(vec!["foo", "bar"], suggestions);
}

#[test]
fn testInvalidatesTagsForAllPoolsByDefault() {
    let foo = pool(true);
    let bar = pool(true);

    let mut tester = CommandTester::new(create_command(vec![
        ("foo", foo.value()),
        ("bar", bar.value()),
    ]));

    let ret = tester
        .execute(
            php_array!["tags" => tags_to_invalidate()],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(SUCCESS, ret);
    assert_eq!(
        vec![vec![tags_to_invalidate()]],
        foo.calls("invalidateTags")
    );
    assert_eq!(
        vec![vec![tags_to_invalidate()]],
        bar.calls("invalidateTags")
    );
}

#[test]
fn testCanInvalidateSpecificPools() {
    let foo = pool(true);
    let bar = pool(true);

    let mut tester = CommandTester::new(create_command(vec![
        ("foo", foo.value()),
        ("bar", bar.value()),
    ]));

    let ret = tester
        .execute(
            php_array!["tags" => tags_to_invalidate(), "--pool" => php_array!["foo"]],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(SUCCESS, ret);
    assert_eq!(
        vec![vec![tags_to_invalidate()]],
        foo.calls("invalidateTags")
    );
    assert_eq!(0, bar.calls("invalidateTags").len());
}

#[test]
fn testCommandFailsIfPoolNotFound() {
    let foo = pool(true);
    let bar = pool(true);

    let mut tester = CommandTester::new(create_command(vec![
        ("foo", foo.value()),
        ("bar", bar.value()),
    ]));

    let ret = tester
        .execute(
            php_array!["tags" => tags_to_invalidate(), "--pool" => php_array!["invalid", "foo"]],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(FAILURE, ret);
    assert_eq!(
        vec![vec![tags_to_invalidate()]],
        foo.calls("invalidateTags")
    );
    assert_eq!(0, bar.calls("invalidateTags").len());
}

#[test]
fn testCommandFailsIfPoolNotTaggable() {
    let foo = MockPool::new("stdClass", Vec::new());
    let bar = pool(true);

    let mut tester = CommandTester::new(create_command(vec![
        ("foo", foo.value()),
        ("bar", bar.value()),
    ]));

    let ret = tester
        .execute(
            php_array!["tags" => tags_to_invalidate()],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(FAILURE, ret);
    assert_eq!(0, foo.calls("invalidateTags").len());
    assert_eq!(
        vec![vec![tags_to_invalidate()]],
        bar.calls("invalidateTags")
    );
}

#[test]
fn testCommandFailsIfInvalidatingTagsFails() {
    let foo = pool(false);
    let bar = pool(true);

    let mut tester = CommandTester::new(create_command(vec![
        ("foo", foo.value()),
        ("bar", bar.value()),
    ]));

    let ret = tester
        .execute(
            php_array!["tags" => tags_to_invalidate()],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(FAILURE, ret);
    assert_eq!(
        vec![vec![tags_to_invalidate()]],
        foo.calls("invalidateTags")
    );
    assert_eq!(
        vec![vec![tags_to_invalidate()]],
        bar.calls("invalidateTags")
    );
}
