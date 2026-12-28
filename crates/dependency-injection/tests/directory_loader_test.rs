//! Tests/Loader/DirectoryLoaderTest.php at symfony/dependency-injection
//! 7e8d8611. Names and assertions are PHPUnit's. `directory/simple.php`
//! is ported as a Rust function, registered on the `PhpFileLoader` under
//! its path. Tests skip, with a note, when `upstream/` is not fetched.
//!
//! Upstream: symfony/dependency-injection Tests/Loader/DirectoryLoaderTest.php

use std::sync::Arc;

use loader_support::assert_error;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_dependency_injection::ContainerBuilder;
use php2rs_rustfony_dependency_injection::loader::{
    DirectoryLoader, IniFileLoader, PhpFile, PhpFileLoader, Returned, SharedContainer,
    YamlFileLoader, shared,
};
use symfony_config::FileLocator;
use symfony_config::loader::{LoaderInterface, LoaderResolver};

use crate::loader_support;

/// Fixtures/directory/simple.php: `$container->setParameter('php', 'php');`.
fn simple() -> PhpFile {
    PhpFile::new(|scope| {
        scope
            .container
            .lock()
            .unwrap()
            .set_parameter("php", "php")?;
        Ok(Returned::Nothing)
    })
}

fn set_up() -> Option<(SharedContainer, Arc<DirectoryLoader>)> {
    let fixtures = loader_support::fixtures()?;
    let locator = Arc::new(FileLocator::new([fixtures.clone()]));
    let container = shared(ContainerBuilder::new());
    let loader = DirectoryLoader::new(container.clone(), locator.clone(), None, false);
    let php = PhpFileLoader::new(container.clone(), locator.clone(), None, false);
    php.register(&format!("{fixtures}/directory/simple.php"), simple());
    let resolver = LoaderResolver::new(vec![
        php,
        IniFileLoader::new(container.clone(), locator.clone(), None, false),
        YamlFileLoader::new(container.clone(), locator, None, false),
        loader.clone(),
    ]);
    loader.set_resolver(resolver);
    Some((container, loader))
}

#[test]
fn testImports() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    let resource = Value::from("directory/import/import.yml");
    // $this->loader->resolve(...)
    let resolved = if loader.supports(&resource, None) {
        let l: Arc<dyn LoaderInterface> = loader.clone();
        l
    } else {
        loader
            .get_resolver()
            .unwrap()
            .resolve(&resource, None)
            .unwrap()
    };
    resolved.load(&resource, None).unwrap();
    assert_eq!(
        &php_array!["ini" => "ini", "yaml" => "yaml"],
        container.lock().unwrap().get_parameter_bag().all(),
        "->load() takes a single file that imports a directory"
    );
}

#[test]
fn testDirectoryCanBeLoadedRecursively() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    loader.load(&Value::from("directory/"), None).unwrap();
    assert!(
        phpunit_equals(
            &Value::Array(php_array!["ini" => "ini", "yaml" => "yaml", "php" => "php"]),
            &Value::Array(container.lock().unwrap().get_parameter_bag().all().clone()),
        ),
        "->load() takes a single directory"
    );
}

#[test]
fn testExceptionIsRaisedWhenDirectoryDoesNotExist() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = loader.load(&Value::from("foo/"), None).unwrap_err();
    assert_error(
        &e,
        "InvalidArgumentException",
        "The file \"foo\" does not exist (in:",
    );
}

#[test]
fn testSupports() {
    let loader = DirectoryLoader::new(
        shared(ContainerBuilder::new()),
        Arc::new(FileLocator::default()),
        None,
        false,
    );

    assert!(
        loader.supports(&Value::from("directory/"), None),
        "->supports(\"directory/\") returns true"
    );
    assert!(
        loader.supports(&Value::from("directory/"), Some(b"directory")),
        "->supports(\"directory/\", \"directory\") returns true"
    );
    assert!(
        !loader.supports(&Value::from("directory"), None),
        "->supports(\"directory\") returns false"
    );
    assert!(
        loader.supports(&Value::from("directory"), Some(b"directory")),
        "->supports(\"directory\", \"directory\") returns true"
    );
    assert!(
        !loader.supports(&Value::from("directory"), Some(b"foo")),
        "->supports(\"directory\", \"foo\") returns false"
    );
}
