//! Tests/Loader/Configurator/ContainerConfiguratorTest.php at
//! symfony/dependency-injection 9b34cad8. The functions' positional
//! arguments after `$indexAttribute` are what
//! [`tagged_iterator_with`] takes.
//!
//! Not ported: testImportForwardsExcludeAndIgnoreErrors (a PHPUnit mock
//! of `PhpFileLoader`); `PhpFileLoaderTest`'s fixtures import through the
//! real loader.
//!
//! Upstream: symfony/dependency-injection Tests/Loader/Configurator/ContainerConfiguratorTest.php

use php_value::{PhpArray, Value};
use symfony_dependency_injection::loader::configurator::{
    tagged_iterator, tagged_iterator_with, tagged_locator, tagged_locator_with,
};

#[test]
fn testTaggedIteratorAcceptsGetPrefixedExclude() {
    let argument = tagged_iterator("foo", None, "get_something", true);

    assert!(argument.is_tagged());
    assert_eq!(vec!["get_something".to_string()], argument.exclude());
}

#[test]
fn testTaggedLocatorAcceptsGetPrefixedExclude() {
    let argument = tagged_locator("foo", None, "get_something", true);

    assert_eq!(
        vec!["get_something".to_string()],
        argument.tagged_iterator_argument().unwrap().exclude()
    );
}

#[test]
fn testTaggedIteratorAcceptsNullExclude() {
    let argument = tagged_iterator("foo", None, Value::Null, true);

    assert!(argument.is_tagged());
    assert_eq!(Vec::<String>::new(), argument.exclude());
    assert!(argument.exclude_self());
}

#[test]
fn testTaggedIteratorBcDetectsNullPositionalDefaultPriorityMethod() {
    let argument = symfony_deprecation_contracts::collect(|| {
        tagged_iterator_with(
            "foo",
            Some("idx"),
            &[Value::from("fetchId"), Value::Null],
            &PhpArray::new(),
        )
    })
    .0;

    assert!(argument.is_tagged());
    assert_eq!(
        Some("fetchId".to_string()),
        argument.default_index_method(false)
    );
    assert_eq!(Vec::<String>::new(), argument.exclude());
}

#[test]
fn testTaggedLocatorBcDetectsNullPositionalDefaultPriorityMethod() {
    let argument = symfony_deprecation_contracts::collect(|| {
        tagged_locator_with(
            "foo",
            Some("idx"),
            &[Value::from("fetchId"), Value::Null],
            &PhpArray::new(),
        )
    })
    .0;

    let tagged = argument.tagged_iterator_argument().unwrap();
    assert_eq!(
        Some("fetchId".to_string()),
        tagged.default_index_method(false)
    );
    assert_eq!(Vec::<String>::new(), tagged.exclude());
}
