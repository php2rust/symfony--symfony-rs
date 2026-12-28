//! `Resources/config/routing/errors.php` and `webhook.php`, loaded by
//! symfony-routing's `PhpFileLoader` from the embedded vendor directory:
//! each route serializes as PHP's, replayed from
//! `tests/data/routing_files.json` (`oracle/recorders/
//! framework_bundle_routing_files.php`, `scripts/record.sh
//! framework-bundle-routing-files`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, vectors};
use php2rs_rustfony_framework_bundle::resources::config::embed_files;
use rstest::rstest;
use serde_json::Value as Json;
use symfony_config::file_locator::FileLocator;
use symfony_routing::loader::PhpFileLoader;

/// `[name, serialize($route)]` of the routes PHP loads from `file`.
fn expected(file: &str) -> Vec<(String, Vec<u8>)> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/routing_files.json"
    ))
    .expect("tests/data/routing_files.json");
    let data: Json = serde_json::from_str(&text).expect("JSON");
    data[file]
        .as_array()
        .expect("routes")
        .iter()
        .map(|row| {
            (
                row[0].as_str().expect("name").to_owned(),
                vectors::base64(row[1].as_str().expect("base64")).expect("base64"),
            )
        })
        .collect()
}

/// `[name, serialize($route)]` of the routes the port loads.
fn loaded(file: &str) -> Vec<(String, Vec<u8>)> {
    embed_files();
    let locator = FileLocator::new(vec![
        "vendor://symfony/framework-bundle/Resources/config/routing",
    ]);
    let loader = PhpFileLoader::new(Arc::new(locator), None);
    let routes = loader.load_collection(&Value::from(file)).expect("load()");
    let collection = routes.lock();
    collection
        .all()
        .into_iter()
        .map(|(name, route)| {
            (
                name.to_string_lossy().into_owned(),
                route.serialize().expect("serialize()").as_bytes().to_vec(),
            )
        })
        .collect()
}

#[rstest]
#[case::errors("errors.php")]
#[case::webhook("webhook.php")]
fn routes_serialize_as_php_routes(#[case] file: &str) {
    assert_eq!(expected(file), loaded(file));
}
