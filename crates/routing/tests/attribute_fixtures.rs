//! The classes of the attribute loader tests: how PHP reflects
//! symfony/routing's `Tests/Fixtures` attribute classes
//! (`tests/data/attribute_fixtures.json`, `scripts/record.sh
//! routing-attribute-fixtures`), the `ExtendedRoute` fixture's
//! constructor, and `TraceableAttributeClassLoader`.
//!
//! Upstream: symfony/routing Tests/Fixtures/TraceableAttributeClassLoader.php Tests/Fixtures/AttributeFixtures/ExtendedRoute.php
#![allow(dead_code)]

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_routing::attribute::{Route as RouteAttribute, RouteArguments, RoutePath};
use php2rs_rustfony_routing::exception::Error;
use php2rs_rustfony_routing::loader::attribute_class_loader::AttributeConstructor;
use php2rs_rustfony_routing::loader::{AttributeClassLoader, AttributeClassLoaderSubclass};
use php2rs_rustfony_routing::route::Route;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::recorded_classes;

/// `Symfony\Component\Routing\Tests\Fixtures\AttributeFixtures\`.
pub const FIXTURES: &str = "Symfony\\Component\\Routing\\Tests\\Fixtures\\AttributeFixtures\\";

/// `upstream/symfony/routing`, where the recorded files are.
pub fn routing_root() -> String {
    format!(
        "{}/../../upstream/symfony/routing",
        env!("CARGO_MANIFEST_DIR")
    )
}

static CLASSES: LazyLock<Arc<ClassRegistry>> = LazyLock::new(|| {
    let json: serde_json::Value =
        serde_json::from_str(include_str!("data/attribute_fixtures.json")).unwrap();
    Arc::new(recorded_classes::registry(&json, &routing_root()))
});

/// The recorded fixture classes.
pub fn classes() -> Arc<ClassRegistry> {
    Arc::clone(&CLASSES)
}

/// `ExtendedRoute::__construct(array|string|null $path = null, ?string
/// $name = null, array $defaults = [])`: `parent::__construct("/{section<(foo|bar|baz)>}" . $path, $name, [], [], array_merge(['section' => 'foo'], $defaults))`.
#[expect(clippy::unnecessary_wraps, reason = "an AttributeConstructor")]
fn extended_route(arguments: &PhpArray) -> Result<RouteAttribute, Error> {
    let get = |position: i64, name: &str| {
        arguments
            .get(&php2rs_compatibility_tools::value::array::Key::Int(
                position,
            ))
            .or_else(|| arguments.get(&php2rs_compatibility_tools::value::array::Key::from(name)))
            .cloned()
    };
    let path = match get(0, "path") {
        Some(Value::String(path)) => path,
        _ => PhpString::default(),
    };
    let name = match get(1, "name") {
        Some(Value::String(name)) => Some(name),
        _ => None,
    };
    let mut defaults: PhpArray = std::iter::once(("section", Value::string("foo"))).collect();
    if let Some(Value::Array(given)) = get(2, "defaults") {
        for (key, value) in given.iter() {
            defaults.insert(key.clone(), value.clone());
        }
    }
    Ok(RouteAttribute::new(RouteArguments {
        path: RoutePath::Path(PhpString::from(
            [b"/{section<(foo|bar|baz)>}".as_slice(), path.as_bytes()].concat(),
        )),
        name,
        defaults,
        methods: Value::Array(PhpArray::new()),
        schemes: Value::Array(PhpArray::new()),
        alias: Value::Array(PhpArray::new()),
        ..RouteArguments::default()
    }))
}

/// The constructors of the fixtures' route attribute classes.
pub fn constructors() -> Vec<(String, AttributeConstructor)> {
    vec![(format!("{FIXTURES}ExtendedRoute"), extended_route)]
}

/// `TraceableAttributeClassLoader`: records the classes it loads.
#[derive(Default)]
pub struct Traceable {
    pub found_classes: Mutex<Vec<String>>,
}

impl Traceable {
    pub fn found(&self) -> Vec<String> {
        self.found_classes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl AttributeClassLoaderSubclass for Traceable {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Routing\\Tests\\Fixtures\\TraceableAttributeClassLoader"
    }

    fn configure_route(
        &self,
        _route: &mut Route,
        _class: &ClassMetadata,
        _method: &MethodMetadata,
        _attr: &RouteAttribute,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn loading(&self, class: &[u8]) {
        self.found_classes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(String::from_utf8_lossy(class).into_owned());
    }
}

/// `new TraceableAttributeClassLoader($env)`.
pub fn traceable(env: Option<&str>) -> Arc<AttributeClassLoader<Traceable>> {
    AttributeClassLoader::with_constructors(Traceable::default(), env, classes(), constructors())
}

/// The tests' anonymous `AttributeClassLoader`: `_controller` is
/// `Class::method`.
pub struct ControllerLoader;

impl AttributeClassLoaderSubclass for ControllerLoader {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Routing\\Loader\\AttributeClassLoader@anonymous"
    }

    fn configure_route(
        &self,
        route: &mut Route,
        class: &ClassMetadata,
        method: &MethodMetadata,
        _attr: &RouteAttribute,
    ) -> Result<(), Error> {
        route.set_default(
            b"_controller",
            Value::string(format!("{}::{}", class.name, method.name)),
        )?;
        Ok(())
    }
}
