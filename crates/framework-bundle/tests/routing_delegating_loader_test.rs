//! Port of Symfony\Bundle\FrameworkBundle\Tests\Routing\DelegatingLoaderTest.php.
//! The resolver and loader mocks count their calls (`expects(once())`);
//! the collection the loader returns is changed in place, as PHP's object.
//!
//! Upstream: symfony/framework-bundle Tests/Routing/DelegatingLoaderTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{PhpArray, Value, php_array};
use symfony_config::loader::{LoaderInterface, LoaderResolver, LoaderResolverInterface};
use symfony_config::{Class as ConfigClass, Error as ConfigError};
use symfony_framework_bundle::routing::DelegatingLoader;
use symfony_routing::route::{Arguments, Route};
use symfony_routing::route_collection::{RouteCollection, RouteCollectionObject};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ROUTE_COMPILER: &str = "Symfony\\Component\\Routing\\RouteCompiler";

/// `createMock(LoaderInterface::class)`: `load()` returns the collection.
struct LoaderMock {
    collection: Arc<RouteCollectionObject>,
    loads: AtomicUsize,
}

impl LoaderInterface for LoaderMock {
    fn class(&self) -> &'static str {
        "Mock_LoaderInterface"
    }

    fn load(&self, _: &Value, _: Option<&[u8]>) -> Result<Value, ConfigError> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        Ok(self.collection.to_value())
    }

    fn supports(&self, _: &Value, _: Option<&[u8]>) -> bool {
        false
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        Err(ConfigError::new(ConfigClass::Logic, "no resolver"))
    }

    fn set_resolver(&self, _: Arc<dyn LoaderResolverInterface>) {}
}

/// `createMock(LoaderResolverInterface::class)`: `resolve()` returns
/// the loader.
struct ResolverMock {
    loader: Arc<LoaderMock>,
    resolves: AtomicUsize,
}

impl LoaderResolverInterface for ResolverMock {
    fn resolve(&self, _: &Value, _: Option<&[u8]>) -> Option<Arc<dyn LoaderInterface>> {
        self.resolves.fetch_add(1, Ordering::SeqCst);
        Some(self.loader.clone())
    }
}

#[test]
fn testConstructorApi() {
    let _ = DelegatingLoader::new(
        LoaderResolver::new(Vec::new()),
        PhpArray::new(),
        PhpArray::new(),
    );
}

#[test]
fn testLoadDefaultOptions() -> TestResult {
    let mut route_collection = RouteCollection::new();
    route_collection.add(
        "foo",
        Route::with(
            "/",
            Arguments {
                options: php_array!["utf8" => false],
                ..Arguments::default()
            },
        )?,
        0,
    );
    route_collection.add(
        "bar",
        Route::with(
            "/",
            Arguments {
                requirements: php_array!["_locale" => "de"],
                options: php_array!["foo" => 123],
                ..Arguments::default()
            },
        )?,
        0,
    );
    let route_collection = RouteCollectionObject::new(route_collection);

    let loader = Arc::new(LoaderMock {
        collection: route_collection.clone(),
        loads: AtomicUsize::new(0),
    });
    let loader_resolver = Arc::new(ResolverMock {
        loader: loader.clone(),
        resolves: AtomicUsize::new(0),
    });

    let delegating_loader = DelegatingLoader::new(
        loader_resolver.clone(),
        php_array!["utf8" => true],
        php_array!["_locale" => "fr|en"],
    );

    let loaded_route_collection = delegating_loader.load_collection(&Value::from("foo"), None)?;
    assert_eq!(2, loaded_route_collection.lock().count());
    assert_eq!(1, loader_resolver.resolves.load(Ordering::SeqCst));
    assert_eq!(1, loader.loads.load(Ordering::SeqCst));

    let routes = route_collection.lock();
    let foo = routes.get(b"foo")?.ok_or("no foo")?;
    let expected = php_array!["compiler_class" => ROUTE_COMPILER, "utf8" => false];
    assert!(Value::Array(expected).identical(&Value::Array(foo.options().clone())));
    assert!(
        Value::Array(php_array!["_locale" => "fr|en"])
            .identical(&Value::Array(foo.requirements().clone()))
    );

    let bar = routes.get(b"bar")?.ok_or("no bar")?;
    let expected = php_array!["compiler_class" => ROUTE_COMPILER, "foo" => 123, "utf8" => true];
    assert!(Value::Array(expected).identical(&Value::Array(bar.options().clone())));
    assert!(
        Value::Array(php_array!["_locale" => "de"])
            .identical(&Value::Array(bar.requirements().clone()))
    );
    Ok(())
}
