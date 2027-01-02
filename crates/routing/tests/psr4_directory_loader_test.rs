//! Port of Symfony\Component\Routing\Tests\Loader\Psr4DirectoryLoaderTest.php.
//!
//! Upstream: symfony/routing Tests/Loader/Psr4DirectoryLoaderTest.php

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_routing::attribute::Route as RouteAttribute;
use php2rs_rustfony_routing::exception::Error;
use php2rs_rustfony_routing::loader::{
    AttributeClassLoader, AttributeClassLoaderSubclass, Psr4DirectoryLoader,
};
use php2rs_rustfony_routing::route::Route;
use php2rs_rustfony_routing::route_collection::RouteCollection;
use symfony_config::file_locator::FileLocator;
use symfony_config::loader::{DelegatingLoader, LoaderInterface, LoaderResolver};
use symfony_dependency_injection::class_metadata::{ClassMetadata, MethodMetadata};

use crate::attribute_fixtures::{ControllerLoader, classes};
use crate::common::{list, loaded, routing_fixtures};

const PSR4: &str = "Symfony\\Component\\Routing\\Tests\\Fixtures\\Psr4Controllers";

fn get_loader(fixtures: &str) -> Arc<DelegatingLoader> {
    let locator = Arc::new(FileLocator::new(vec![fixtures]));
    DelegatingLoader::new(LoaderResolver::new(vec![
        Psr4DirectoryLoader::new(locator, classes()) as Arc<dyn LoaderInterface>,
        AttributeClassLoader::new(ControllerLoader, None, classes()) as Arc<dyn LoaderInterface>,
    ]))
}

fn load(fixtures: &str, resource: PhpArray) -> Result<RouteCollection, symfony_config::Error> {
    get_loader(fixtures)
        .load(&Value::Array(resource), Some(b"attribute"))
        .map(|v| loaded(&v))
}

fn resource(namespace: &str) -> PhpArray {
    [
        ("path", Value::string("Psr4Controllers")),
        ("namespace", Value::string(namespace)),
    ]
    .into_iter()
    .collect()
}

fn load_psr4_controllers(fixtures: &str) -> RouteCollection {
    load(fixtures, resource(PSR4)).unwrap()
}

fn path(collection: &RouteCollection, name: &str) -> String {
    String::from_utf8_lossy(
        collection
            .get(name.as_bytes())
            .unwrap()
            .unwrap()
            .path()
            .as_bytes(),
    )
    .into_owned()
}

fn controller(collection: &RouteCollection, name: &str) -> Option<Value> {
    collection
        .get(name.as_bytes())
        .unwrap()
        .unwrap()
        .default_value(b"_controller")
        .cloned()
}

#[test]
fn testTopLevelController() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    let collection = load_psr4_controllers(&fixtures);
    assert_eq!("/my/route", path(&collection, "my_route"));
    assert_eq!(
        Some(Value::string(format!("{PSR4}\\MyController::__invoke"))),
        controller(&collection, "my_route")
    );
}

#[test]
fn testNestedController() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    let collection = load_psr4_controllers(&fixtures);
    let other = format!("{PSR4}\\SubNamespace\\EvenDeeperNamespace\\MyOtherController");

    assert_eq!(
        "/my/other/route/first",
        path(&collection, "my_other_controller_one")
    );
    assert_eq!(
        &list(&["PUT"]),
        collection
            .get(b"my_other_controller_one")
            .unwrap()
            .unwrap()
            .methods()
    );
    assert_eq!(
        Some(Value::string(format!("{other}::firstAction"))),
        controller(&collection, "my_other_controller_one")
    );

    assert_eq!(
        "/my/other/route/second",
        path(&collection, "my_other_controller_two")
    );
    assert_eq!(
        &list(&["PUT"]),
        collection
            .get(b"my_other_controller_two")
            .unwrap()
            .unwrap()
            .methods()
    );
    assert_eq!(
        Some(Value::string(format!("{other}::secondAction"))),
        controller(&collection, "my_other_controller_two")
    );
}

#[test]
fn testTraitController() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    let collection = load_psr4_controllers(&fixtures);
    assert_eq!(
        "/my/controller/with/a/trait/a/route/from/a/trait",
        path(&collection, "my_controller_with_a_trait")
    );
    assert_eq!(
        Some(Value::string(format!(
            "{PSR4}\\SubNamespace\\MyControllerWithATrait::someAction"
        ))),
        controller(&collection, "my_controller_with_a_trait")
    );
}

#[test]
fn testAbstractController() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    let collection = load_psr4_controllers(&fixtures);
    assert_eq!(
        "/my/child/controller/a/route/from/an/abstract/controller",
        path(&collection, "my_child_controller_from_abstract")
    );
    assert_eq!(
        Some(Value::string(format!(
            "{PSR4}\\SubNamespace\\MyChildController::someAction"
        ))),
        controller(&collection, "my_child_controller_from_abstract")
    );
}

fn excluded(path: &str) -> PhpArray {
    let normalized = path.replace('\\', "/");
    std::iter::once((normalized.trim_end_matches('/'), Value::Bool(true))).collect()
}

#[test]
fn testExcludeSubNamespace() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    let mut resource = resource(PSR4);
    resource.insert(
        "_excluded",
        Value::Array(excluded(&format!(
            "{fixtures}/Psr4Controllers/SubNamespace"
        ))),
    );
    let collection = load(&fixtures, resource).unwrap();

    assert!(collection.get(b"my_route").unwrap().is_some());
    assert!(
        collection
            .get(b"my_other_controller_one")
            .unwrap()
            .is_none()
    );
    assert!(
        collection
            .get(b"my_controller_with_a_trait")
            .unwrap()
            .is_none()
    );
    assert!(
        collection
            .get(b"my_child_controller_from_abstract")
            .unwrap()
            .is_none()
    );
}

#[test]
fn testExcludeSingleFile() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    let mut resource = resource(PSR4);
    resource.insert(
        "_excluded",
        Value::Array(excluded(&format!(
            "{fixtures}/Psr4Controllers/MyController.php"
        ))),
    );
    let collection = load(&fixtures, resource).unwrap();

    assert!(collection.get(b"my_route").unwrap().is_none());
    assert!(collection.get(b"sub_my_route").unwrap().is_some());
    assert!(
        collection
            .get(b"my_other_controller_one")
            .unwrap()
            .is_some()
    );
}

#[test]
fn testPsr4NamespaceTrim() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    for namespace in [
        format!("\\{PSR4}"),
        format!("{PSR4}\\"),
        format!("\\{PSR4}\\"),
    ] {
        let collection = load(&fixtures, resource(&namespace)).unwrap();
        assert_eq!("/my/route", path(&collection, "my_route"), "{namespace}");
        assert_eq!(
            Some(Value::string(format!("{PSR4}\\MyController::__invoke"))),
            controller(&collection, "my_route"),
            "{namespace}"
        );
    }
}

#[test]
fn testInvalidPsr4Namespace() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    let cases = [
        (
            "App\\Application/Controllers",
            "Namespace \"App\\Application/Controllers\" is not a valid PSR-4 prefix.",
        ),
        (
            "App\\Contro llers",
            "Namespace \"App\\Contro llers\" is not a valid PSR-4 prefix.",
        ),
    ];
    for (namespace, message) in cases {
        let e = load(&fixtures, resource(namespace)).err().unwrap();
        assert_eq!(
            "Symfony\\Component\\Routing\\Exception\\InvalidArgumentException",
            e.class().name()
        );
        assert_eq!(message.as_bytes(), e.get_message());
    }
}

/// A [`ControllerLoader`] that keeps the classes `load()` gets.
struct Importing(Arc<Mutex<Vec<String>>>);

impl AttributeClassLoaderSubclass for Importing {
    fn class(&self) -> &str {
        ControllerLoader.class()
    }

    fn configure_route(
        &self,
        route: &mut Route,
        class: &ClassMetadata,
        method: &MethodMetadata,
        attr: &RouteAttribute,
    ) -> Result<(), Error> {
        ControllerLoader.configure_route(route, class, method, attr)
    }

    fn loading(&self, class: &[u8]) {
        let class = String::from_utf8_lossy(class).into_owned();
        self.0.lock().unwrap().push(class);
    }
}

#[test]
fn testNestedControllersAreImportedOnce() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    let imported = Arc::new(Mutex::new(Vec::new()));
    let locator = Arc::new(FileLocator::new(vec![fixtures.as_str()]));
    let loader = DelegatingLoader::new(LoaderResolver::new(vec![
        Psr4DirectoryLoader::new(locator, classes()) as Arc<dyn LoaderInterface>,
        AttributeClassLoader::new(Importing(imported.clone()), None, classes())
            as Arc<dyn LoaderInterface>,
    ]));

    loader
        .load(&Value::Array(resource(PSR4)), Some(b"attribute"))
        .unwrap();

    let imported = imported.lock().unwrap();
    let unique: BTreeSet<&String> = imported.iter().collect();
    assert!(!imported.is_empty());
    assert_eq!(unique.len(), imported.len(), "{imported:?}");
}
