//! Port of Symfony\Component\Routing\Tests\Loader\AttributeDirectoryLoaderTest.php.
//!
//! Upstream: symfony/routing Tests/Loader/AttributeDirectoryLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_routing::loader::{AttributeClassLoader, AttributeDirectoryLoader};
use symfony_config::file_locator::FileLocator;
use symfony_config::loader::LoaderInterface;

use crate::attribute_fixtures::{Traceable, traceable};
use crate::common::routing_fixtures;

struct Setup {
    class_loader: Arc<AttributeClassLoader<Traceable>>,
    loader: Arc<AttributeDirectoryLoader<Traceable>>,
    fixtures: String,
}

fn set_up() -> Option<Setup> {
    let fixtures = routing_fixtures()?;
    let class_loader = traceable(None);
    let loader = AttributeDirectoryLoader::new(
        Arc::new(FileLocator::new(Vec::<&str>::new())),
        Arc::clone(&class_loader),
    );
    Some(Setup {
        class_loader,
        loader,
        fixtures,
    })
}

const ATTRIBUTED: &str = "Symfony\\Component\\Routing\\Tests\\Fixtures\\AttributedClasses\\";

#[test]
fn testLoad() {
    let Some(t) = set_up() else { return };
    t.loader
        .load_path(
            &Value::string(format!("{}/AttributedClasses", t.fixtures)),
            None,
        )
        .unwrap();
    assert_eq!(
        vec![
            format!("{ATTRIBUTED}BarClass"),
            format!("{ATTRIBUTED}BazClass"),
            format!("{ATTRIBUTED}EncodingClass"),
            format!("{ATTRIBUTED}FooClass"),
        ],
        t.class_loader.subclass().found()
    );
}

#[test]
fn testSupports() {
    let Some(t) = set_up() else { return };
    let fixtures_dir = Value::string(t.fixtures.as_str());

    assert!(
        t.loader.supports(&fixtures_dir, None),
        "->supports() returns true if the resource is loadable"
    );
    assert!(
        !t.loader.supports(&Value::string("foo.foo"), None),
        "->supports() returns true if the resource is loadable"
    );

    assert!(
        t.loader.supports(&fixtures_dir, Some(b"attribute")),
        "->supports() checks the resource type if specified"
    );
    assert!(
        !t.loader.supports(&fixtures_dir, Some(b"foo")),
        "->supports() checks the resource type if specified"
    );
}

#[test]
fn testItSupportsAnyAttribute() {
    let Some(t) = set_up() else { return };
    assert!(t.loader.supports(
        &Value::string(format!("{}/even-with-not-existing-folder", t.fixtures)),
        Some(b"attribute")
    ));
}

#[test]
fn testLoadFileIfLocatedResourceIsFile() {
    let Some(t) = set_up() else { return };
    t.loader
        .load_path(
            &Value::string(format!("{}/AttributedClasses/FooClass.php", t.fixtures)),
            None,
        )
        .unwrap();
    assert_eq!(
        vec![format!("{ATTRIBUTED}FooClass")],
        t.class_loader.subclass().found()
    );
}

#[test]
fn testLoadAbstractClass() {
    let Some(t) = set_up() else { return };
    assert!(
        t.loader
            .load_path(
                &Value::string(format!(
                    "{}/AttributedClasses/AbstractClass.php",
                    t.fixtures
                )),
                None,
            )
            .unwrap()
            .is_none()
    );
    assert_eq!(Vec::<String>::new(), t.class_loader.subclass().found());
}
