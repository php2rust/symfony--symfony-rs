//! Replays `data/services.json` (`oracle/recorders/framework_bundle_services.php`,
//! `scripts/record.sh framework-bundle-services`): each of `FrameworkBundle`'s
//! service files loaded by a `PhpFileLoader` into an empty container, and
//! the definitions, aliases and parameters it leaves, compared with PHP's
//! field by field.
//!
//! The recorder runs on the demo's install, where symfony/string's
//! `LazyString` exists; here the class registry has it.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_framework_bundle::resources::config::{CONFIG_DIR, php_files};
use serde_json::{Value as Json, json};
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::loader::{PhpFileLoader, shared};

use crate::dump::{deprecation, difference, dump_definition, key, value};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/services.json"
    ))
    .expect("tests/data/services.json");
    serde_json::from_str(&text).expect("JSON")
});

/// The files not ported yet.
const NOT_PORTED: &[&str] = &["validator.php"];

fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(
        "Symfony\\Component\\String\\LazyString",
    ));
    registry.add_class(ClassMetadata::class(
        "Symfony\\Component\\ExpressionLanguage\\ConstantFunctionProvider",
    ));
    Arc::new(registry)
}

/// `$loader->load($file)` on an empty container, dumped as the recorder
/// does.
fn load(file: &str) -> Json {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(classes());
    let container = shared(container);
    let dir = format!("vendor://{CONFIG_DIR}");
    let loader = PhpFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new([dir.as_bytes()])),
        None,
        false,
    );
    for (path, php) in php_files() {
        loader.register(&path, php);
    }
    if let Err(e) = loader.load(&Value::from(file), None) {
        return json!({"file": file, "error": [e.class().name(), String::from_utf8_lossy(e.get_message())]});
    }
    let c = container.lock().expect("container");
    let definitions: Vec<Json> = c
        .get_definitions()
        .iter()
        .filter(|(id, _)| *id != "service_container")
        .map(|(id, d)| {
            let mut entry = json!({"id": id});
            if let (Json::Object(entry), Json::Object(fields)) =
                (&mut entry, dump_definition(d, Some(id)))
            {
                entry.extend(fields);
            }
            entry
        })
        .collect();
    let aliases: Vec<Json> = c
        .get_aliases()
        .iter()
        .filter(|(id, _)| {
            *id != "Psr\\Container\\ContainerInterface"
                && *id != "Symfony\\Component\\DependencyInjection\\ContainerInterface"
        })
        .map(|(id, a)| {
            json!([
                id,
                a.id(),
                a.is_public(),
                if a.is_deprecated() {
                    deprecation(a.deprecation(id))
                } else {
                    Json::Null
                }
            ])
        })
        .collect();
    let parameters: Vec<Json> = c
        .get_parameter_bag()
        .all()
        .iter()
        .map(|(k, v)| json!([key(k), value(v)]))
        .collect();
    json!({
        "file": file,
        "definitions": definitions,
        "aliases": aliases,
        "parameters": parameters,
    })
}

#[test]
fn service_files_load_as_in_php() {
    let files = DATA.as_array().expect("files");
    assert_eq!(21, files.len());
    let mut failures = Vec::new();
    for expected in files {
        let file = expected["file"].as_str().expect("file");
        if NOT_PORTED.contains(&file) {
            continue;
        }
        if let Some(d) = difference(file, expected, &load(file)) {
            failures.push(d);
        }
    }
    assert!(
        failures.is_empty(),
        "{} files differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
