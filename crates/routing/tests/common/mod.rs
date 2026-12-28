//! Helpers shared by the ported routing tests.
//!
//! Upstream: none
#![allow(dead_code)]

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

pub type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `['key' => 'value', ...]` with string values.
pub fn strings(pairs: &[(&str, &str)]) -> PhpArray {
    pairs.iter().map(|(k, v)| (*k, Value::string(*v))).collect()
}

/// `['key' => value, ...]`.
pub fn values(pairs: Vec<(&str, Value)>) -> PhpArray {
    pairs.into_iter().collect()
}

/// `['a', 'b', ...]`.
pub fn list(items: &[&str]) -> PhpArray {
    PhpArray::list(items.iter().map(|s| Value::string(*s)))
}

pub fn s(text: &str) -> PhpString {
    PhpString::from(text)
}

/// `upstream/symfony/routing/Tests/Fixtures`, or `None` (with a note on
/// stderr) when `upstream/` is not fetched.
pub fn routing_fixtures() -> Option<String> {
    let dir = format!(
        "{}/../../upstream/symfony/routing/Tests/Fixtures",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::path::Path::new(&dir).is_dir() {
        String::from_utf8(php2rs_compatibility_tools::value::path::realpath(
            dir.as_bytes(),
        )?)
        .ok()
    } else {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        None
    }
}

/// The collection a loader returned.
pub fn loaded(value: &Value) -> php2rs_rustfony_routing::route_collection::RouteCollection {
    php2rs_rustfony_routing::route_collection::RouteCollectionObject::of(value)
        .unwrap()
        .lock()
        .clone()
}

/// PHPUnit's `assertEquals()` of two `RouteCollection`s: the same
/// routes (by name), priorities, aliases and resources, in any order.
pub fn assert_collection_eq(
    expected: &php2rs_rustfony_routing::route_collection::RouteCollection,
    actual: &php2rs_rustfony_routing::route_collection::RouteCollection,
) {
    let names = |c: &php2rs_rustfony_routing::route_collection::RouteCollection| {
        let mut n: Vec<PhpString> = c.all().into_iter().map(|(n, _)| n.clone()).collect();
        n.sort();
        n
    };
    assert_eq!(names(expected), names(actual), "route names");
    for (name, route) in expected.all() {
        let other = actual.get(name).unwrap().unwrap();
        assert!(
            php2rs_compatibility_tools::value::vectors::phpunit_equals(
                &route.to_value(),
                &other.to_value()
            ),
            "route {name:?}: expected {route:#?}, got {other:#?}"
        );
        assert_eq!(
            expected.priority(name),
            actual.priority(name),
            "priority of {name:?}"
        );
    }
    let aliases = |c: &php2rs_rustfony_routing::route_collection::RouteCollection| {
        let mut a: Vec<(PhpString, php2rs_rustfony_routing::alias::Alias)> = c
            .aliases()
            .into_iter()
            .map(|(n, a)| (n.clone(), a.clone()))
            .collect();
        a.sort_by(|x, y| x.0.cmp(&y.0));
        a
    };
    assert_eq!(aliases(expected), aliases(actual), "aliases");
    let resources = |c: &php2rs_rustfony_routing::route_collection::RouteCollection| {
        let mut r: Vec<String> = c
            .resources()
            .iter()
            .map(|r| String::from_utf8_lossy(&r.to_string()).into_owned())
            .collect();
        r.sort();
        r
    };
    assert_eq!(resources(expected), resources(actual), "resources");
}

/// Whether the collection has `new GlobResource($prefix, $pattern, false)`.
pub fn has_glob_resource(
    collection: &php2rs_rustfony_routing::route_collection::RouteCollection,
    prefix: &str,
    pattern: &str,
) -> bool {
    let glob = symfony_config::resource::GlobResource::new(
        prefix.as_bytes(),
        pattern.as_bytes(),
        false,
        false,
        PhpArray::new(),
    )
    .unwrap();
    let expected = symfony_config::resource::ResourceInterface::to_string(&glob);
    collection
        .resources()
        .iter()
        .any(|r| r.to_string() == expected)
}
