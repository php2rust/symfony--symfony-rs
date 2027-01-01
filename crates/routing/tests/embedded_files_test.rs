//! The route files of an embedded package (`vendor://`) load as those of
//! a directory.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_routing::loader::{DirectoryLoader, GlobFileLoader, YamlFileLoader};
use rstest::rstest;
use symfony_config::FileLocator;
use symfony_config::loader::{LoaderInterface, LoaderResolver};
use symfony_finder::embedded::embed;

use crate::common::loaded;

/// The names of the routes of `resource`, with the loaders of an
/// application.
fn names(resource: &str, r#type: Option<&[u8]>) -> Vec<String> {
    embed(
        "acme/blog/config/routes.yaml",
        b"imported: { resource: routes/ , type: directory }",
    );
    embed("acme/blog/config/routes/b.yaml", b"b: { path: /b }");
    embed("acme/blog/config/routes/a.yaml", b"a: { path: /a }");
    embed("acme/blog/config/routes/more/c.yaml", b"c: { path: /c }");
    let locator = Arc::new(FileLocator::new(Vec::<&str>::new()));
    let yaml = YamlFileLoader::new(locator.clone(), None);
    let directory = DirectoryLoader::new(locator.clone(), None);
    let glob = GlobFileLoader::new(locator, None);
    let _resolver = LoaderResolver::new(vec![yaml.clone(), directory, glob]);
    let loader = yaml.get_resolver().unwrap();
    let resource = Value::from(resource);
    let loader = loader.resolve(&resource, r#type).unwrap();
    let routes = loaded(&loader.load(&resource, r#type).unwrap());
    let names = routes.all().into_iter().map(|(name, _)| name);
    names
        .map(|name| name.to_string_lossy().into_owned())
        .collect()
}

#[rstest]
#[case::file("vendor://acme/blog/config/routes/a.yaml", None, &["a"])]
#[case::import("vendor://acme/blog/config/routes.yaml", None, &["a", "b", "c"])]
#[case::directory("vendor://acme/blog/config/routes/more", Some("directory"), &["c"])]
#[case::glob("vendor://acme/blog/config/routes/*.yaml", Some("glob"), &["a", "b"])]
fn embedded_routes_are_loaded(
    #[case] resource: &str,
    #[case] r#type: Option<&str>,
    #[case] expected: &[&str],
) {
    assert_eq!(names(resource, r#type.map(str::as_bytes)), expected);
}

#[test]
fn a_missing_embedded_file_is_an_error() {
    let locator = Arc::new(FileLocator::new(Vec::<&str>::new()));
    let resource = Value::from("vendor://acme/blog/config/none.yaml");
    let error = YamlFileLoader::new(locator, None)
        .load(&resource, None)
        .unwrap_err();

    let message = String::from_utf8_lossy(error.get_message());
    assert!(message.contains("none.yaml"), "{message}");
}
