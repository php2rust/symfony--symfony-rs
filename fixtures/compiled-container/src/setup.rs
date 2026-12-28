//! The fixture application's container builder: the class registry, the
//! services loaded from `config/services.yaml`, compiled. `build.rs`
//! compiles it to Rust; the tests also create its services with
//! `ContainerBuilder::get()`.
//!
//! Upstream: none

use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::loader::{YamlFileLoader, shared};

/// The fixture's class registry.
pub fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    crate::classes::register(&mut registry);
    Arc::new(registry)
}

/// The compiled container builder of the services in `config_dir`, or
/// the loader's or the compiler's message.
pub fn container_builder(config_dir: &Path) -> Result<ContainerBuilder, String> {
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(registry());
    let container = shared(builder);
    let locator = Arc::new(FileLocator::new([
        php2rs_compatibility_tools::value::path::from_path(config_dir),
    ]));
    YamlFileLoader::new(container.clone(), locator, None, false)
        .load(&Value::from("services.yaml"), None)
        .map_err(|e| e.to_string())?;
    let mut builder = std::mem::take(
        &mut *container
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    builder.compile(false).map_err(|e| e.to_string())?;
    Ok(builder)
}
