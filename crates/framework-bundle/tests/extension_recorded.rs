//! Replays `data/extension.json` (`oracle/recorders/framework_bundle_extension.php`,
//! `scripts/record.sh framework-bundle-extension`): `FrameworkExtension::load()`
//! of each recorded configuration into a container made as upstream's
//! `FrameworkExtensionTestCase::createContainer()` makes it, compared with
//! PHP's container definition by definition (the first case in full, the
//! others by what they change), or the exception PHP threw, and the
//! deprecations triggered.
//!
//! The classes PHP found are the class registry, with their files moved
//! under a temporary root where the fixture project, the fixture bundle and
//! the translation files the recorder listed are made again; paths in the
//! dumps are compared from that root.
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use php_value::vectors::decode;
use php_value::{PhpArray, Value};
use serde_json::{Value as Json, json};
use symfony_dependency_injection::class_metadata::{
    ClassKind, ClassMetadata, ClassRegistry, MethodMetadata, PropertyMetadata,
};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::{BundleInterface, ServicesBundle};
use symfony_dependency_injection::{ContainerBuilder, ParameterBag};
use symfony_framework_bundle::dependency_injection::{FrameworkExtension, Platform};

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
    "project/translations/messages.fr.yaml",
    "project/translations/messages.en.xlf",
    "project/translations/README",
    "project/extra/validators.de.yaml",
    "bundle/Resources/translations/admin.en.xlf",
    "bundle/Resources/translations/admin.de.xlf",
    "bundle/Resources/config/validation.yaml",
    "bundle/Resources/config/validation/b.xml",
    "bundle/Resources/config/validation/a.yml",
    "bundle/Resources/config/validation/c.txt",
    "project/config/validator/x.yaml",
    "project/mapping/m.xml",
    "project/mapping/bad.txt",
    "project/mapping/dir/n.yaml",
    "bundle/Resources/public/app.css",
    "bundle/Resources/config/serialization.xml",
    "bundle/Resources/config/serialization.yml",
    "bundle/Resources/config/serialization/s.yaml",
    "bundle/Resources/config/serialization/t.xml",
    "project/config/serializer/p.yml",
];

/// The temporary root, with forward slashes, its fixtures made; its real
/// path, as `realpath()` gives the mapping files.
static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-framework-extension-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("root");
    let real = symfony_finder::fs::realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    let root = String::from_utf8(real).expect("UTF-8 root");
    let vendor_files = DATA["files"].as_array().expect("files").iter().map(|f| {
        f.as_str()
            .expect("file")
            .strip_prefix("ROOT/")
            .expect("a file under ROOT")
            .to_owned()
    });
    for file in FIXTURES.iter().map(|f| (*f).to_owned()).chain(vendor_files) {
        let path = dir.join(&file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("fixture directory");
        std::fs::write(&path, b"").expect("fixture file");
    }
    root
});

/// A recorded path (from `ROOT`) where the replay runs.
fn relocate_str(s: &str) -> String {
    s.replace("ROOT", &ROOT)
}

/// The recorder's typed values have their paths from `/tmp/fb` and
/// `/demo/vendor`; here they are under the root.
fn relocate(value: &Value) -> Value {
    match value {
        Value::String(s) => {
            let text = s.to_string_lossy();
            if text.contains("/tmp/fb") || text.contains("/demo/vendor/") {
                Value::from(
                    text.replace("/demo/vendor/", &format!("{}/vendor/", *ROOT))
                        .replace("/tmp/fb", &ROOT),
                )
            } else {
                value.clone()
            }
        }
        Value::Array(a) => Value::Array(a.iter().map(|(k, v)| (k.clone(), relocate(v))).collect()),
        other => other.clone(),
    }
}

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
        if let Some(file) = entry[2].as_str() {
            class = class.with_file(&relocate_str(file));
        }
        class = class.with_abstract(entry[3].as_bool().expect("abstract"));
        for property in entry[4].as_array().expect("properties") {
            class = class.with_property(PropertyMetadata {
                name: property.as_str().expect("property").to_owned(),
                ..PropertyMetadata::default()
            });
        }
        for method in entry[5].as_array().expect("methods") {
            class = class.with_method(MethodMetadata::public(method.as_str().expect("method")));
        }
        for constant in entry[6].as_array().expect("constants") {
            let name = constant[0].as_str().expect("constant name");
            class = class.with_constant(name, decode(&constant[1]).expect("constant value"));
        }
        class.interfaces = entry[7]
            .as_array()
            .expect("interfaces")
            .iter()
            .map(|i| i.as_str().expect("interface").to_owned())
            .collect();
        registry.add_class(class);
    }
    Arc::new(registry)
}

fn platform() -> Platform {
    Platform {
        extensions: DATA["extensions"]
            .as_array()
            .expect("extensions")
            .iter()
            .map(|e| e.as_str().expect("extension").to_owned())
            .collect(),
        ..Platform::default()
    }
}

/// `createContainer()` with `kernel.debug`, then the extension's load.
fn load(debug: bool, configs: &[PhpArray]) -> Result<ContainerBuilder, (String, String)> {
    // The tree's docUrl() asks Composer for the bundle's version.
    symfony_config::composer::set_installed_versions([(
        "symfony/framework-bundle",
        Some("8.1.11.0"),
    )]);
    let Value::Array(mut parameters) = relocate(&decode(&DATA["parameters"]).expect("parameters"))
    else {
        panic!("parameters");
    };
    parameters.insert("kernel.debug", Value::Bool(debug));
    let mut parameters_first = PhpArray::new();
    parameters_first.insert("kernel.debug", Value::Bool(debug));
    for (k, v) in parameters.iter() {
        parameters_first.insert(k.clone(), v.clone());
    }
    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::env_placeholder(&parameters_first).expect("parameter bag"),
    );
    container.set_class_registry(classes());
    let error = |e: symfony_dependency_injection::Error| (e.class(), e.message());
    ServicesBundle::bundle()
        .get_container_extension()
        .map_err(error)?
        .expect("extension")
        .load(&[], &mut container)
        .map_err(error)?;
    FrameworkExtension::new(platform())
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
                .map(|p| (json_key(&p[0]), p[1].clone()))
                .collect();
            (section.clone(), pairs)
        })
        .collect()
}

/// A JSON key (PHP gives int keys for numeric ids) as a string.
fn json_key(key: &Json) -> String {
    key.as_str().map_or_else(|| key.to_string(), str::to_owned)
}

#[test]
#[expect(clippy::too_many_lines, reason = "one replay loop over the outcomes")]
fn extension_loads_as_in_php() {
    let base = base();
    let mut failures = Vec::new();
    let cases = DATA["cases"].as_array().expect("cases");
    for case in cases {
        let name = case[0].as_str().expect("name");
        let debug = case[1].as_bool().expect("debug");
        let Value::Array(configs) = relocate(&decode(&case[2]).expect("configs")) else {
            panic!("{name}: configs");
        };
        let configs: Vec<PhpArray> = configs
            .values()
            .map(|c| c.as_array().cloned().expect("config"))
            .collect();
        let expected_deprecations: Vec<String> = case[4]
            .as_array()
            .expect("deprecations")
            .iter()
            .map(|d| d.as_str().expect("deprecation").to_owned())
            .collect();

        let (result, deprecations) =
            symfony_deprecation_contracts::collect(|| load(debug, &configs));
        let deprecations: Vec<String> = deprecations
            .iter()
            .map(|d| {
                relocate_str(&String::from_utf8_lossy(&d.message)).replace(ROOT.as_str(), "ROOT")
            })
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
                let actual = dump(&container);
                for (section, expected) in &base {
                    let expected = Json::Array(
                        expected
                            .iter()
                            .map(|(id, d)| json!({"id": id, "dump": d}))
                            .collect(),
                    );
                    let actual = Json::Array(
                        actual[section.as_str()]
                            .iter()
                            .map(|(id, d)| json!({"id": id, "dump": d}))
                            .collect(),
                    );
                    if let Some(d) = difference(&format!("{name}.{section}"), &expected, &actual) {
                        failures.push(d);
                    }
                }
            }
            (_, Ok(container)) => {
                let actual = dump(&container);
                for (section, base_entries) in &base {
                    let delta = &outcome[1][section.as_str()];
                    let mut expected: BTreeMap<String, Json> =
                        base_entries.iter().cloned().collect();
                    for removed in delta["removed"].as_array().expect("removed") {
                        expected.remove(&json_key(removed));
                    }
                    for changed in delta["changed"].as_array().expect("changed") {
                        expected.insert(json_key(&changed[0]), changed[1].clone());
                    }
                    let actual: BTreeMap<String, Json> =
                        actual[section.as_str()].iter().cloned().collect();
                    let expected = Json::Object(expected.into_iter().collect());
                    let actual = Json::Object(actual.into_iter().collect());
                    if let Some(d) = difference(&format!("{name}.{section}"), &expected, &actual) {
                        failures.push(d);
                    }
                }
            }
        }
        if deprecations != expected_deprecations {
            failures.push(format!(
                "{name}: deprecations\n  php:  {expected_deprecations:?}\n  rust: {deprecations:?}"
            ));
        }
    }
    let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!(
        "symfony-rs-framework-extension-{}",
        std::process::id()
    )));
    assert!(
        failures.is_empty(),
        "{} differences in {} cases:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}
