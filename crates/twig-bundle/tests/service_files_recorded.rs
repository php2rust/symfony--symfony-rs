//! Replays `data/services.json` (`oracle/recorders/framework_bundle_services.php
//! twig-bundle`, `scripts/record.sh twig-bundle-services`): each of
//! `TwigBundle`'s service files loaded by a `PhpFileLoader` into an empty
//! container, and the definitions, aliases and parameters it leaves,
//! compared with PHP's field by field.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_twig_bundle::resources::config::{CONFIG_DIR, php_files};
use serde_json::{Value as Json, json};
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;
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

/// `$loader->load($file)` on an empty container, dumped as the recorder
/// does.
fn load(file: &str) -> Json {
    let container = ContainerBuilder::new();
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

/// The recorded tags of the service `id` of `file`.
pub fn tags(file: &str, id: &str) -> Json {
    let files = DATA.as_array().expect("files");
    let file = files.iter().find(|f| f["file"] == file).expect("a file");
    let definitions = file["definitions"].as_array().expect("definitions");
    let definition = definitions
        .iter()
        .find(|d| d["id"] == id)
        .expect("a service");
    definition["tags"].clone()
}

#[test]
fn service_files_load_as_in_php() {
    let files = DATA.as_array().expect("files");
    assert_eq!(6, files.len());
    let mut failures = Vec::new();
    for expected in files {
        let file = expected["file"].as_str().expect("file");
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
