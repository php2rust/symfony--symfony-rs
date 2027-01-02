//! Replays `data/extension.json` (`oracle/recorders/twig_bundle_extension.php`,
//! `scripts/record.sh twig-bundle-extension`):
//!
//! - the `YamlReferenceDumper` reference of the `twig` tree, byte for
//!   byte;
//! - each recorded `processConfiguration()` call: the processed
//!   configuration (identical, keys in order) or the exception's class and
//!   message;
//! - `TwigExtension::load()` of each recorded configuration into a
//!   container made as upstream's `TwigExtensionTest::createContainer()`
//!   makes it, compared with PHP's container definition by definition (the
//!   first case in full, the others by what they change), or the exception
//!   PHP threw;
//!
//! with the deprecations triggered. The recorded install has version 8.1.9,
//! whose `twig.extension.profiler` has no `kernel.reset` tag: its tags are
//! those recorded from the current service file (`data/services.json`). The classes PHP found are the class
//! registry, with this crate's own ([`register_classes`]); the fixture
//! project and bundles are made again under a temporary root, and paths in
//! the dumps are compared from that root.
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::vectors::{Outcome, decode, outcome};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_twig_bundle::dependency_injection::{Configuration, TwigExtension};
use php2rs_rustfony_twig_bundle::register_classes;
use serde_json::{Value as Json, json};
use symfony_config::Processor;
use symfony_config::definition::dumper::yaml_reference_dumper::YamlReferenceDumper;
use symfony_dependency_injection::class_metadata::{ClassKind, ClassMetadata, ClassRegistry};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::{ContainerBuilder, ParameterBag};

use crate::dump::{deprecation, difference, dump_definition, key, value};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/extension.json"
    ))
    .expect("tests/data/extension.json");
    serde_json::from_str(&text).expect("JSON")
});

/// The recorder's fixture files, under the root.
const FIXTURES: &[&str] = &[
    "project/templates/layout.html.twig",
    "project/templates/bundles/AcmeBundle/layout.html.twig",
    "project/templates/bundles/NoViewsBundle/layout.html.twig",
    "project/other/layout.html.twig",
    "AcmeBundle/Resources/views/layout.html.twig",
    "OtherBundle/templates/layout.html.twig",
    "Foo/Resources/views/layout.html.twig",
    "Foo/templates/layout.html.twig",
    "my%2Fother%2Fbranch/templates/layout.html.twig",
];

/// The recorder's root.
const PHP_ROOT: &str = "/tmp/tb";

fn root_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("symfony-rs-twig-extension-{}", std::process::id()))
}

/// The temporary root, with forward slashes, its fixtures made.
static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = root_dir();
    for file in FIXTURES {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("fixture directory");
        std::fs::write(&path, b"").expect("fixture file");
    }
    dir.to_string_lossy().replace('\\', "/")
});

/// The recorder's typed values have their paths from `/tmp/tb`; here they
/// are under the root.
fn relocate(value: &Value) -> Value {
    match value {
        Value::String(s) => {
            let text = s.to_string_lossy();
            if text.contains(PHP_ROOT) {
                Value::from(text.replace(PHP_ROOT, &ROOT))
            } else {
                value.clone()
            }
        }
        Value::Array(a) => Value::Array(a.iter().map(|(k, v)| (k.clone(), relocate(v))).collect()),
        other => other.clone(),
    }
}

/// The classes PHP found, and this crate's.
fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    for entry in DATA["classes"].as_array().expect("classes") {
        let name = entry[0].as_str().expect("class name");
        let kind = match entry[1].as_str() {
            None => continue,
            Some("class") => ClassKind::Class,
            Some("interface") => ClassKind::Interface,
            Some("enum") => ClassKind::Enum,
            Some("trait") => ClassKind::Trait,
            Some(other) => panic!("unknown kind {other}"),
        };
        let mut class = ClassMetadata::class(name);
        class.kind = kind;
        class.interfaces = entry[2]
            .as_array()
            .expect("interfaces")
            .iter()
            .map(|i| i.as_str().expect("interface").to_owned())
            .collect();
        registry.add_class(class);
    }
    register_classes(&mut registry);
    Arc::new(registry)
}

/// The tree's `docUrl()` asks Composer for the bundle's version.
fn set_version() {
    symfony_config::composer::set_installed_versions([(
        "symfony/twig-bundle",
        DATA["version"].as_str(),
    )]);
}

/// `===` of processed configurations: keys in order.
fn identical(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|((ka, va), (kb, vb))| ka == kb && identical(va, vb))
        }
        _ => a.identical(b),
    }
}

#[test]
fn the_yaml_reference_is_upstreams() {
    set_version();
    let expected = DATA["dump"].as_str().expect("dump");
    let actual = YamlReferenceDumper::new()
        .dump(&Configuration::new())
        .expect("dump");
    let actual = String::from_utf8_lossy(&actual);
    assert_eq!(expected, actual);
}

#[test]
fn configuration_processes_as_in_php() {
    set_version();
    let mut failures = Vec::new();
    let cases = DATA["configuration"].as_array().expect("configuration");
    for case in cases {
        let name = case[0].as_str().expect("name");
        let configs = decode(&case[1]).expect("configs");
        let Value::Array(configs) = configs else {
            panic!("{name}: configs");
        };
        let expected = outcome(&case[2]).expect("outcome");
        let expected_deprecations: Vec<String> = case[3]
            .as_array()
            .expect("deprecations")
            .iter()
            .map(|d| d.as_str().expect("deprecation").to_owned())
            .collect();

        let (result, deprecations) = symfony_deprecation_contracts::collect(|| {
            Processor::new().process_configuration(&Configuration::new(), &configs)
        });
        let deprecations: Vec<String> = deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect();
        let actual = match result {
            Ok(config) => Outcome::Value(Value::Array(config)),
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

/// `createContainer()` with the case's parameters, then the extension's
/// load.
fn load(overrides: &PhpArray, configs: &[Value]) -> Result<ContainerBuilder, (String, String)> {
    set_version();
    let Value::Array(defaults) = relocate(&decode(&DATA["parameters"]).expect("parameters")) else {
        panic!("parameters");
    };
    // `$override + $parameters`
    let mut parameters = overrides.clone();
    parameters.union(&defaults);
    let error = |e: symfony_dependency_injection::Error| (e.class(), e.message());
    let mut container =
        ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).map_err(error)?);
    container.set_class_registry(classes());
    TwigExtension::new()
        .load(configs, &mut container)
        .map_err(error)?;
    Ok(container)
}

/// The recorder's `$dump`: each section as a map from id to its dump,
/// in order.
fn dump(c: &ContainerBuilder) -> BTreeMap<&'static str, Vec<(String, Json)>> {
    let mut sections: BTreeMap<&'static str, Vec<(String, Json)>> = BTreeMap::new();
    sections.insert(
        "definitions",
        c.get_definitions()
            .iter()
            .map(|(id, d)| (id.to_string(), dump_definition(d, Some(id))))
            .collect(),
    );
    sections.insert(
        "aliases",
        c.get_aliases()
            .iter()
            .map(|(id, a)| {
                (
                    id.to_string(),
                    json!([
                        a.id(),
                        a.is_public(),
                        if a.is_deprecated() {
                            deprecation(a.deprecation(id))
                        } else {
                            Json::Null
                        }
                    ]),
                )
            })
            .collect(),
    );
    sections.insert(
        "parameters",
        c.get_parameter_bag()
            .all()
            .iter()
            .map(|(k, v)| (json_key(&key(k)), value(v)))
            .collect(),
    );
    sections.insert(
        "instanceof",
        c.get_autoconfigured_instanceof()
            .iter()
            .map(|(class, d)| (class.to_string(), dump_definition(d, None)))
            .collect(),
    );
    sections.insert(
        "attributes",
        c.get_attribute_autoconfigurators()
            .iter()
            .map(|(class, configurators)| (class.to_string(), json!(configurators.len())))
            .collect(),
    );
    // Paths from the root, as the recorder writes them.
    for entries in sections.values_mut() {
        for (_, dump) in entries.iter_mut() {
            let text = dump.to_string().replace(ROOT.as_str(), "ROOT");
            *dump = serde_json::from_str(&text).expect("JSON");
        }
    }
    sections
}

const PROFILER_EXTENSION: &str = "twig.extension.profiler";

/// The recorded base as maps.
fn base() -> BTreeMap<String, Vec<(String, Json)>> {
    DATA["base"]
        .as_object()
        .expect("base")
        .iter()
        .map(|(section, pairs)| {
            let pairs = pairs
                .as_array()
                .expect("pairs")
                .iter()
                .map(|p| {
                    let (id, mut dump) = (json_key(&p[0]), p[1].clone());
                    if section == "definitions" && id == PROFILER_EXTENSION {
                        dump["tags"] = crate::service_files_recorded::tags("twig.php", &id);
                    }
                    (id, dump)
                })
                .collect();
            (section.clone(), pairs)
        })
        .collect()
}

/// A JSON key (PHP gives int keys for numeric ids) as a string.
fn json_key(key: &Json) -> String {
    key.as_str().map_or_else(|| key.to_string(), str::to_owned)
}

/// The differences between the base with a case's delta applied and the
/// container.
fn delta_differences(
    name: &str,
    base: &BTreeMap<String, Vec<(String, Json)>>,
    delta: &Json,
    container: &ContainerBuilder,
) -> Vec<String> {
    let actual = dump(container);
    let mut failures = Vec::new();
    for (section, base_entries) in base {
        let delta = &delta[section.as_str()];
        let mut expected: BTreeMap<String, Json> = base_entries.iter().cloned().collect();
        for removed in delta["removed"].as_array().expect("removed") {
            expected.remove(&json_key(removed));
        }
        for changed in delta["changed"].as_array().expect("changed") {
            expected.insert(json_key(&changed[0]), changed[1].clone());
        }
        let actual: BTreeMap<String, Json> = actual[section.as_str()].iter().cloned().collect();
        let expected = Json::Object(expected.into_iter().collect());
        let actual = Json::Object(actual.into_iter().collect());
        if let Some(d) = difference(&format!("{name}.{section}"), &expected, &actual) {
            failures.push(d);
        }
    }
    failures
}

/// The base compared in full, in order.
fn base_differences(
    name: &str,
    base: &BTreeMap<String, Vec<(String, Json)>>,
    container: &ContainerBuilder,
) -> Vec<String> {
    let actual = dump(container);
    let entries = |pairs: &[(String, Json)]| {
        Json::Array(
            pairs
                .iter()
                .map(|(id, d)| json!({"id": id, "dump": d}))
                .collect(),
        )
    };
    base.iter()
        .filter_map(|(section, expected)| {
            difference(
                &format!("{name}.{section}"),
                &entries(expected),
                &entries(&actual[section.as_str()]),
            )
        })
        .collect()
}

#[test]
fn extension_loads_as_in_php() {
    let base = base();
    let mut failures = Vec::new();
    let cases = DATA["cases"].as_array().expect("cases");
    for case in cases {
        let name = case[0].as_str().expect("name");
        let Value::Array(overrides) = relocate(&decode(&case[1]).expect("parameters")) else {
            panic!("{name}: parameters");
        };
        let Value::Array(configs) = relocate(&decode(&case[2]).expect("configs")) else {
            panic!("{name}: configs");
        };
        let configs: Vec<Value> = configs.values().cloned().collect();
        let expected_deprecations: Vec<String> = case[4]
            .as_array()
            .expect("deprecations")
            .iter()
            .map(|d| d.as_str().expect("deprecation").to_owned())
            .collect();

        let (result, deprecations) =
            symfony_deprecation_contracts::collect(|| load(&overrides, &configs));
        let deprecations: Vec<String> = deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).replace(ROOT.as_str(), "ROOT"))
            .collect();

        let outcome = &case[3];
        match (outcome[0].as_str().expect("outcome"), result) {
            ("throws", Err((class, message))) => {
                let message = message.replace(ROOT.as_str(), "ROOT");
                if outcome[1] != class.as_str() || outcome[2] != message.as_str() {
                    failures.push(format!(
                        "{name}: throws\n  php:  {} {}\n  rust: {class} {message}",
                        outcome[1], outcome[2]
                    ));
                }
            }
            ("throws", Ok(_)) => {
                failures.push(format!("{name}: php throws {} {}", outcome[1], outcome[2]));
            }
            (_, Err((class, message))) => {
                failures.push(format!("{name}: rust throws {class} {message}"));
            }
            ("base", Ok(container)) => {
                failures.extend(base_differences(name, &base, &container));
            }
            (_, Ok(container)) => {
                failures.extend(delta_differences(name, &base, &outcome[1], &container));
            }
        }
        if deprecations != expected_deprecations {
            failures.push(format!(
                "{name}: deprecations\n  php:  {expected_deprecations:?}\n  rust: {deprecations:?}"
            ));
        }
    }
    let _ = std::fs::remove_dir_all(root_dir());
    assert!(
        failures.is_empty(),
        "{} differences in {} cases:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}
