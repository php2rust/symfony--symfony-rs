//! Tests/Loader/Configurator/ContainerConfiguratorTest.php at
//! symfony/dependency-injection v8.2.2. The functions' positional
//! arguments after `$indexAttribute` are what
//! [`tagged_iterator_with`] takes.
//!
//! testImportForwardsExcludeAndIgnoreErrors mocks `PhpFileLoader`
//! upstream; here a real loader imports registered files from a temporary
//! directory, and the test checks which files it loaded.
//!
//! Upstream: symfony/dependency-injection Tests/Loader/Configurator/ContainerConfiguratorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::ContainerBuilder;
use php2rs_rustfony_dependency_injection::argument::TaggedClassMapArgument;
use php2rs_rustfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, tagged_class_map, tagged_iterator, tagged_iterator_with, tagged_locator,
    tagged_locator_with,
};
use php2rs_rustfony_dependency_injection::loader::{
    IgnoreErrors, PhpFile, PhpFileLoader, Returned, shared,
};
use symfony_config::FileLocator;

/// `$configurator->import('services/*.php', null, 'not_found',
/// ['services/excluded/*'])` from `/path/file.php`: the loader gets the
/// directory of the file as its current directory, the resource, the type,
/// `ignoreErrors` and the excluded paths. Upstream checks the arguments of a
/// mock; this test loads files from a temporary directory instead. The second
/// import (`services/*/*.php`) shows that the excluded paths are used.
#[test]
fn testImportForwardsExcludeAndIgnoreErrors() {
    let dir = std::env::temp_dir().join(format!(
        "sf_container_configurator_import_{}",
        std::process::id()
    ));
    for sub in ["services/excluded", "services/kept"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    let files = [
        "file.php",
        "services/a.php",
        "services/b.php",
        "services/excluded/c.php",
        "services/kept/d.php",
    ];
    for file in files {
        std::fs::write(dir.join(file), "").unwrap();
    }
    let path = dir.to_string_lossy().replace('\\', "/");

    let container = shared(ContainerBuilder::new());
    let loader = PhpFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new(Vec::<String>::new())),
        None,
        false,
    );
    let seen = Arc::new(Mutex::new(Vec::new()));
    for file in &files[1..] {
        let seen = seen.clone();
        let name = (*file).to_string();
        loader.register(
            &format!("{path}/{file}"),
            PhpFile::new(move |_| {
                seen.lock().unwrap().push(name.clone());
                Ok(Returned::Nothing)
            }),
        );
    }
    let file = format!("{path}/file.php");
    let configurator = ContainerConfigurator::new(container, loader, &file, &file, None);
    let exclude = Value::Array(php_array!["services/excluded/*"]);

    let first = configurator.import("services/*.php", None, IgnoreErrors::NotFound, &exclude);
    let second = configurator.import("services/*/*.php", None, IgnoreErrors::NotFound, &exclude);
    std::fs::remove_dir_all(&dir).unwrap();
    first.unwrap();
    second.unwrap();

    let mut seen = seen.lock().unwrap().clone();
    seen.sort();
    assert_eq!(
        vec!["services/a.php", "services/b.php", "services/kept/d.php"],
        seen
    );
}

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
fn testTaggedClassMap() {
    let assert_equals = |tag: &str, index: Option<&str>, exclude: &[&str], actual: Value| {
        let exclude = exclude.iter().map(|e| (*e).to_owned()).collect();
        let expected = Value::from(TaggedClassMapArgument::new(tag, index, exclude));
        assert!(
            phpunit_equals(&expected, &actual),
            "expected {expected:?}, got {actual:?}"
        );
    };
    assert_equals(
        "foo",
        None,
        &[],
        tagged_class_map("foo", None, PhpArray::new()).into(),
    );
    assert_equals(
        "foo",
        Some("key"),
        &["Baz"],
        tagged_class_map("foo", Some("key"), "Baz").into(),
    );
    assert_equals(
        "foo",
        None,
        &["Baz", "Qux"],
        tagged_class_map("foo", None, php_array!["Baz", "Qux"]).into(),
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
