//! Tests/Loader/ClosureLoaderTest.php: a PHP closure is a
//! [`RouteClosure`].
//!
//! Upstream: symfony/routing Tests/Loader/ClosureLoaderTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_routing::loader::{ClosureLoader, RouteClosure};
use php2rs_rustfony_routing::route::Route;
use php2rs_rustfony_routing::route_collection::{RouteCollection, RouteCollectionObject};
use symfony_config::loader::LoaderInterface;

#[test]
fn testSupports() {
    let loader = ClosureLoader::new(None);

    let closure = RouteClosure::new(|_| Ok(Value::Null)).to_value();

    assert!(
        loader.supports(&closure, None),
        "->supports() returns true if the resource is loadable"
    );
    assert!(
        !loader.supports(&Value::from("foo.foo"), None),
        "->supports() returns true if the resource is loadable"
    );

    assert!(
        loader.supports(&closure, Some(b"closure")),
        "->supports() checks the resource type if specified"
    );
    assert!(
        !loader.supports(&closure, Some(b"foo")),
        "->supports() checks the resource type if specified"
    );
}

#[test]
fn testLoad() {
    let loader = ClosureLoader::new(Some("some-env"));

    let route = Route::new("/").unwrap();
    let added = route.clone();
    let routes = loader
        .load_collection(
            &RouteClosure::new(move |env| {
                assert_eq!(Some("some-env"), env);

                let mut routes = RouteCollection::new();

                routes.add("foo", added.clone(), 0);

                Ok(RouteCollectionObject::new(routes).to_value())
            })
            .to_value(),
        )
        .unwrap();

    assert_eq!(
        Some(&route),
        routes.lock().get(b"foo").unwrap(),
        "->load() loads a \\Closure resource"
    );
}
