//! Tests/Loader/ObjectLoaderTest.php. `TestObjectLoader` is an
//! [`ObjectLoaderSubclass`]; its services are PHP objects written in
//! Rust. A Rust object has no PHP class file, so `TestObjectLoader`
//! names this file as the file of `TestObjectLoaderRouteService`, which
//! upstream's `addClassResource()` finds by reflection.
//!
//! Upstream: symfony/routing Tests/Loader/ObjectLoaderTest.php

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_routing::loader::{ObjectLoader, ObjectLoaderSubclass};
use php2rs_rustfony_routing::route::Route;
use php2rs_rustfony_routing::route_collection::{RouteCollection, RouteCollectionObject};
use symfony_config::Error as ConfigError;
use symfony_config::loader::LoaderInterface;

#[derive(Default)]
struct TestObjectLoader {
    loader_map: HashMap<Vec<u8>, Value>,
}

impl ObjectLoaderSubclass for TestObjectLoader {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Routing\\Tests\\Loader\\TestObjectLoader"
    }

    fn supports(&self, _resource: &Value, _type: Option<&[u8]>) -> bool {
        // return 'service';
        true
    }

    fn get_object(&self, id: &[u8]) -> Result<Value, ConfigError> {
        Ok(self.loader_map.get(id).cloned().unwrap_or_default())
    }

    fn class_files(&self, _object: &Value) -> Vec<Vec<u8>> {
        vec![concat!(env!("CARGO_MANIFEST_DIR"), "/tests/object_loader_test.rs").into()]
    }
}

/// `TestObjectLoaderRouteService`.
#[derive(Debug)]
struct TestObjectLoaderRouteService {
    collection: Arc<RouteCollectionObject>,
    env: Option<String>,
}

impl PhpObject for TestObjectLoaderRouteService {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Routing\\Tests\\Loader\\TestObjectLoaderRouteService"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["loadRoutes".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("loadRoutes") {
            return None;
        }
        let env = arguments
            .get(1)
            .and_then(Value::to_php_string)
            .map(|e| e.to_string_lossy().into_owned());
        if self.env != env {
            return Some(Err(Thrown::new(
                "InvalidArgumentException",
                format!(
                    "Expected env \"{}\", \"{}\" given.",
                    self.env.clone().unwrap_or_default(),
                    env.unwrap_or_default()
                ),
                0,
            )));
        }
        Some(Ok(self.collection.to_value()))
    }
}

/// The mock of `CustomRouteLoader`: `loadRoutes()` returns
/// `'NOT_A_COLLECTION'`, once.
#[derive(Debug, Default)]
struct CustomRouteLoaderMock {
    calls: AtomicUsize,
}

impl PhpObject for CustomRouteLoaderMock {
    fn class(&self) -> &'static str {
        "MockObject_CustomRouteLoader"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["loadRoutes".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("loadRoutes").then(|| {
            self.calls.fetch_add(1, Ordering::Relaxed);
            Ok(Value::from("NOT_A_COLLECTION"))
        })
    }
}

#[test]
fn testLoadCallsServiceAndReturnsCollection() {
    // create a basic collection that will be returned
    let mut routes = RouteCollection::new();
    routes.add("foo", Route::new("/foo").unwrap(), 0);
    let collection = RouteCollectionObject::new(routes);

    let mut subclass = TestObjectLoader::default();
    subclass.loader_map.insert(
        b"my_route_provider_service".to_vec(),
        Value::Object(Arc::new(TestObjectLoaderRouteService {
            collection: Arc::clone(&collection),
            env: Some("some-env".to_owned()),
        })),
    );
    let loader = ObjectLoader::new(subclass, Some("some-env"));

    let actual_routes = loader
        .load_collection(
            &Value::from("my_route_provider_service::loadRoutes"),
            Some(b"service"),
        )
        .unwrap();

    assert!(Arc::ptr_eq(&collection, &actual_routes));
    // the service file should be listed as a resource
    assert!(!actual_routes.lock().resources().is_empty());
}

#[test]
fn testExceptionWithoutSyntax() {
    for resource_string in [
        "Foo:Bar:baz",
        "Foo::Bar::baz",
        "Foo:",
        "Foo::",
        ":Foo",
        "::Foo",
    ] {
        let loader = ObjectLoader::new(TestObjectLoader::default(), None);

        let error = loader
            .load(&Value::from(resource_string), None)
            .unwrap_err();

        assert!(error.class().is_invalid_argument(), "{resource_string}");
    }
}

#[test]
fn testExceptionOnNoObjectReturned() {
    let mut subclass = TestObjectLoader::default();
    subclass
        .loader_map
        .insert(b"my_service".to_vec(), Value::from("NOT_AN_OBJECT"));
    let loader = ObjectLoader::new(subclass, None);

    let error = loader
        .load(&Value::from("my_service::method"), None)
        .unwrap_err();

    assert_eq!("TypeError", error.class().name());
}

#[test]
fn testExceptionOnBadMethod() {
    let mut subclass = TestObjectLoader::default();
    subclass.loader_map.insert(
        b"my_service".to_vec(),
        Value::Object(Arc::new(GenericObject::new("stdClass", PhpArray::new()))),
    );
    let loader = ObjectLoader::new(subclass, None);

    let error = loader
        .load(&Value::from("my_service::method"), None)
        .unwrap_err();

    assert_eq!("BadMethodCallException", error.class().name());
}

#[test]
fn testExceptionOnMethodNotReturningCollection() {
    let service = Arc::new(CustomRouteLoaderMock::default());
    let mut subclass = TestObjectLoader::default();
    subclass
        .loader_map
        .insert(b"my_service".to_vec(), Value::Object(service.clone()));
    let loader = ObjectLoader::new(subclass, None);

    let error = loader
        .load(&Value::from("my_service::loadRoutes"), None)
        .unwrap_err();

    assert_eq!("LogicException", error.class().name());
    assert_eq!(1, service.calls.load(Ordering::Relaxed));
}
