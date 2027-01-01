//! Configuration files that a bundle embeds in the program
//! (`vendor://`): the loaders read them as PHP reads the files of a phar.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use rstest::{fixture, rstest};
use symfony_config::Error;
use symfony_config::file_locator::FileLocator;
use symfony_config::loader::{LoaderInterface, LoaderResolver};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::loader::{
    DirectoryLoader, IniFileLoader, SharedContainer, YamlFileLoader, shared,
};
use symfony_finder::embedded::embed;

const SERVICES: &str = "\
imports:
    - { resource: 'services/*.yaml' }
parameters:
    own: 1
";

const IMPORTED: &str = "\
parameters:
    version: !php/const App\\Shop::VERSION
";

/// The container, its YAML loader and the resolver, which must live.
type KernelLoader = (SharedContainer, Arc<YamlFileLoader>, Arc<LoaderResolver>);

/// A container that knows the class of the embedded files, and the
/// loaders of a kernel.
#[fixture]
fn kernel_loader() -> KernelLoader {
    let dir = embed("acme/shop/services.yaml", SERVICES.as_bytes());
    let dir = dir.trim_end_matches("/services.yaml");
    embed("acme/shop/services/version.yaml", IMPORTED.as_bytes());
    embed("acme/shop/ini/values.ini", b"[parameters]\nsize = big\n");
    embed("acme/shop/invalid.yaml", b"a: [1");

    let mut classes = ClassRegistry::new();
    classes
        .add_class(ClassMetadata::class("App\\Shop").with_constant("VERSION", Value::from("2.3")));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(classes));
    let container = shared(container);

    let locator = || Arc::new(FileLocator::new([dir.to_owned()]));
    let yaml = YamlFileLoader::new(Arc::clone(&container), locator(), None, false);
    let loaders: Vec<Arc<dyn LoaderInterface>> = vec![
        yaml.clone(),
        IniFileLoader::new(Arc::clone(&container), locator(), None, false),
        DirectoryLoader::new(Arc::clone(&container), locator(), None, false),
    ];
    // The loaders hold the resolver weakly.
    let resolver = LoaderResolver::new(loaders);
    (container, yaml, resolver)
}

#[rstest]
#[case::own_parameter("services.yaml", "own", Value::Int(1))]
#[case::constant_in_an_import("services.yaml", "version", Value::from("2.3"))]
#[case::directory_of_ini_files("ini/", "size", Value::from("big"))]
fn an_embedded_file_is_loaded(
    kernel_loader: KernelLoader,
    #[case] resource: &str,
    #[case] parameter: &str,
    #[case] expected: Value,
) {
    let (container, loader, _resolver) = kernel_loader;

    loader
        .file_loader()
        .base()
        .import(&Value::from(resource), None, false, None, &Value::Null)
        .unwrap();

    let value = container.lock().unwrap().get_parameter(parameter).unwrap();
    assert_eq!(value, expected);
}

#[rstest]
#[case::missing(
    "none.yaml",
    "The file \"none.yaml\" does not exist (in: \"vendor://acme/shop\")."
)]
#[case::invalid(
    "invalid.yaml",
    "The file \"vendor://acme/shop/invalid.yaml\" does not contain valid YAML: Malformed inline YAML string at line 1 (near \"a: [1\")."
)]
fn an_error_names_the_embedded_file(
    kernel_loader: KernelLoader,
    #[case] file: &str,
    #[case] expected: &str,
) {
    let error: Error = kernel_loader.1.load(&Value::from(file), None).unwrap_err();

    assert_eq!(String::from_utf8_lossy(error.get_message()), expected);
}
