//! Replays `data/configuration.json`
//! (`oracle/recorders/framework_bundle_configuration.php`,
//! `scripts/record.sh framework-bundle-configuration`): the
//! `YamlReferenceDumper` reference of the `framework` tree with debug on
//! and off, byte for byte, then each recorded `processConfiguration()`
//! call: the processed configuration (identical, keys in order) or the
//! exception's class and message, and the deprecations triggered.
//!
//! The classes the oracle found (`class_exists()`, `interface_exists()`,
//! `willBeAvailable()`) and the recorder's `App\Workflow` fixtures are in
//! the class registry.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::vectors::{Outcome, decode, outcome};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_framework_bundle::dependency_injection::Configuration;
use serde_json::Value as Json;
use symfony_config::Processor;
use symfony_config::definition::dumper::yaml_reference_dumper::YamlReferenceDumper;
use symfony_dependency_injection::class_metadata::{ClassKind, ClassMetadata, ClassRegistry};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/configuration.json"
    ))
    .expect("tests/data/configuration.json");
    serde_json::from_str(&text).expect("JSON")
});

/// The oracle's classes and the recorder's fixtures.
fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    for entry in DATA["classes"].as_array().expect("classes") {
        let name = entry[0].as_str().expect("class name");
        if !entry[1].as_bool().expect("exists") {
            continue;
        }
        registry.add_class(if name.ends_with("Interface") {
            ClassMetadata::interface(name)
        } else {
            ClassMetadata::class(name)
        });
    }
    let mut places = ClassMetadata::class("App\\Workflow\\Places");
    places.kind = ClassKind::Enum;
    registry.add_class(places);
    let mut states = ClassMetadata::class("App\\Workflow\\States");
    for (name, value) in [
        ("DRAFT", "draft"),
        ("REVIEW", "review"),
        ("PUBLISHED", "published"),
        ("OTHER", "other"),
    ] {
        states = states.with_constant(name, Value::from(value));
    }
    registry.add_class(states);
    registry.add_class(ClassMetadata::class("App\\Workflow\\Subject"));
    Arc::new(registry)
}

fn configuration(debug: bool) -> Configuration {
    // docUrl() asks Composer for the bundle's version.
    symfony_config::composer::set_installed_versions([(
        "symfony/framework-bundle",
        Some("8.2.2.0"),
    )]);
    Configuration::new(Some(debug), classes())
}

#[test]
fn the_yaml_reference_is_upstreams() {
    for dump in DATA["dumps"].as_array().expect("dumps") {
        let debug = dump[0].as_bool().expect("debug");
        let expected = dump[1].as_str().expect("dump");
        let actual = YamlReferenceDumper::new()
            .dump(&configuration(debug))
            .expect("dump");
        let actual = String::from_utf8_lossy(&actual);
        if actual != expected {
            let line = actual
                .lines()
                .zip(expected.lines())
                .position(|(a, e)| a != e)
                .unwrap_or_else(|| actual.lines().count().min(expected.lines().count()));
            panic!(
                "debug {debug}: line {} differs\n  rust: {:?}\n  php:  {:?}",
                line + 1,
                actual.lines().nth(line),
                expected.lines().nth(line)
            );
        }
    }
}

/// `array_intersect_key($config, $keys)` with the input's top-level keys,
/// dashes as underscores.
fn trimmed(config: &PhpArray, configs: &PhpArray) -> PhpArray {
    let mut keys: Vec<Vec<u8>> = Vec::new();
    for c in configs.values() {
        if let Value::Array(c) = c {
            for k in c.keys() {
                let k: Vec<u8> = symfony_config::php::key_bytes(k)
                    .into_iter()
                    .map(|b| if b == b'-' { b'_' } else { b })
                    .collect();
                keys.push(k);
            }
        }
    }
    let mut out = PhpArray::new();
    for (k, v) in config.iter() {
        if keys.contains(&symfony_config::php::key_bytes(k)) {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

/// PHP's `===` with keys in order.
fn identical(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|((ka, va), (kb, vb))| ka == kb && identical(va, vb))
        }
        (Value::Object(_), Value::Object(_)) => {
            let case = |v: &Value| {
                v.as_object().and_then(|o| {
                    o.downcast_ref::<EnumCase>()
                        .map(|c| (o.class().to_owned(), c.name().to_owned()))
                })
            };
            case(a).is_some() && case(a) == case(b)
        }
        _ => a.identical(b),
    }
}

#[test]
fn processed_configurations_are_upstreams() {
    let mut failures = Vec::new();
    let cases = DATA["cases"].as_array().expect("cases");
    for case in cases {
        let name = case[0].as_str().expect("name");
        let debug = case[1].as_bool().expect("debug");
        let Value::Array(configs) = decode(&case[2]).expect("configs") else {
            panic!("{name}: configs");
        };
        let expected = outcome(&case[3]).expect("outcome");
        let expected_deprecations: Vec<String> = case[4]
            .as_array()
            .expect("deprecations")
            .iter()
            .map(|d| d.as_str().expect("deprecation").to_owned())
            .collect();
        let full = name.starts_with("default") || name.starts_with("empty");

        let (result, deprecations) = symfony_deprecation_contracts::collect(|| {
            Processor::new().process_configuration(&configuration(debug), &configs)
        });
        let deprecations: Vec<String> = deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect();
        let actual = match result {
            Ok(config) => Outcome::Value(Value::Array(if full {
                config
            } else {
                trimmed(&config, &configs)
            })),
            Err(e) => Outcome::Throws {
                class: e.class().name().to_owned(),
                message: String::from_utf8_lossy(e.get_message()).into_owned(),
            },
        };
        let same = match (&expected, &actual) {
            (Outcome::Value(e), Outcome::Value(a)) => identical(e, a),
            (e, a) => e == a,
        };
        if !same {
            failures.push(format!("{name}:\n  php:  {expected:?}\n  rust: {actual:?}"));
        } else if deprecations != expected_deprecations {
            failures.push(format!(
                "{name}: deprecations\n  php:  {expected_deprecations:?}\n  rust: {deprecations:?}"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}
