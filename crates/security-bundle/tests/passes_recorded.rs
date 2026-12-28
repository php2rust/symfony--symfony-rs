//! The classes of the compiler-pass tests' compiled containers, recorded
//! from PHP (`scripts/record.sh security-bundle-passes` ->
//! `tests/data/passes.json`), for tests that compile a container with the
//! extension: the passes check what a class implements and read a
//! subscriber's `getSubscribedEvents()` from them.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::PhpArray;
use serde_json::Value as Json;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::{ClassMetadata, ContainerBuilder, recorded_classes};
use php2rs_rustfony_security_bundle::dependency_injection::security::access_token::oidc_token_handler_factory::{
    HTTP_CLIENT_INTERFACE, JOSE_ALGORITHM,
};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/passes.json"
    ))
    .expect("tests/data/passes.json");
    serde_json::from_str(&text).expect("JSON")
});

static CLASSES: LazyLock<Arc<ClassRegistry>> = LazyLock::new(|| {
    let mut classes = recorded_classes::registry(&DATA["classes"], "vendor:/");
    // packages of the bundle's tests that the recording's installation
    // does not have
    for class in [HTTP_CLIENT_INTERFACE, JOSE_ALGORITHM] {
        classes.add_class(ClassMetadata::interface(class));
    }
    Arc::new(classes)
});

/// `new ContainerBuilder()` as PHP's autoloader sees the classes, with
/// symfony/security-bundle installed (the tree's `docUrl()`).
pub(crate) fn container() -> ContainerBuilder {
    symfony_config::composer::set_installed_versions([(
        "symfony/security-bundle",
        DATA["version"].as_str(),
    )]);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::clone(&CLASSES));
    container
}

/// What the file `Fixtures/php/<name>.php` of `CompleteConfigurationTestCase`
/// gives the security extension: its configs, its imports' included.
pub(crate) fn fixture(name: &str) -> Option<PhpArray> {
    let typed = DATA["fixtures"].get(name)?;
    php2rs_compatibility_tools::value::vectors::decode(typed)
        .ok()
        .and_then(|value| value.as_array().cloned())
}

/// The names of the recorded `Fixtures/php` files.
pub(crate) fn fixture_names() -> Vec<String> {
    DATA["fixtures"]
        .as_object()
        .map_or_else(Vec::new, |fixtures| fixtures.keys().cloned().collect())
}
