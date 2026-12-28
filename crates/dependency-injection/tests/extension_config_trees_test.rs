//! Tests/Compiler/ExtensionConfigTreesTest.php at
//! symfony/dependency-injection v8.2.2. Names and assertions are
//! PHPUnit's. `CountingConfiguration::$builds` is a counter of the
//! extension. A tree is watched (`CountingConfiguration::$tree`) by an
//! object in an attribute of its node, which is freed with the tree.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/ExtensionConfigTreesTest.php

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use php2rs_rustfony_dependency_injection::compiler::{
    CompilerPassInterface, ExtensionConfigTrees, JsonSchemaConfigDumpPass,
    PhpConfigReferenceDumpPass,
};
use php2rs_rustfony_dependency_injection::extension::ExtensionInterface;
use php2rs_rustfony_dependency_injection::kernel::{BundleInterface, ServicesBundle};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Result};
use symfony_config::definition::ConfigurationInterface;
use symfony_config::definition::builder::TreeBuilder;

const PASSES: &str = "Symfony\\Component\\DependencyInjection\\Compiler\\";

/// `setUp()` / `tearDown()`.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sf_test_extension_config_trees_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// The path as PHP sees it: `/` separators.
    fn path(&self) -> String {
        self.0.to_string_lossy().replace('\\', "/")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `CountingConfiguration::$builds` and `::$tree`.
#[derive(Default)]
struct Counts {
    builds: AtomicUsize,
    tree: Mutex<Option<Weak<dyn PhpObject>>>,
}

impl Counts {
    /// `CountingConfiguration::$tree->get()`.
    fn has_tree(&self) -> bool {
        let tree = self.tree.lock().unwrap();
        tree.as_ref().unwrap().upgrade().is_some()
    }
}

struct CountingConfiguration(Arc<Counts>);

impl ConfigurationInterface for CountingConfiguration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        self.0.builds.fetch_add(1, Ordering::SeqCst);
        let probe = StdClass::object(PhpArray::new());
        if let Value::Object(object) = &probe {
            *self.0.tree.lock().unwrap() = Some(Arc::downgrade(object));
        }
        let tree_builder = TreeBuilder::new("counting")?;
        tree_builder
            .get_root_node()
            .children()
            .scalar_node("name")?
            .attribute("probe", probe)
            .end()
            .end();
        Ok(tree_builder)
    }
}

struct CountingExtension(Arc<Counts>);

impl ExtensionInterface for CountingExtension {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\CountingExtension"
    }

    fn load(&self, _configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        "counting".to_owned()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(CountingConfiguration(Arc::clone(&self.0))))
    }
}

/// A container with `CountingExtension`; symfony/yaml is installed.
fn container(counts: &Arc<Counts>) -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class("Symfony\\Component\\Yaml\\Yaml"));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .set_parameter(".container.known_envs", php_array!["dev"])
        .unwrap();
    container.register_extension(Arc::new(CountingExtension(Arc::clone(counts))));
    container
}

#[test]
fn testDumpPassesBuildEachTreeOnce() {
    let dir = TempDir::new("once");
    let counts = Arc::new(Counts::default());
    let mut container = container(&counts);
    let config_trees = ExtensionConfigTrees::new(PhpArray::new());
    let reference = format!("{}/reference.php", dir.path());
    let schema = format!("{}/schema.json", dir.path());

    PhpConfigReferenceDumpPass::new(reference.as_str(), config_trees.clone())
        .process(&mut container)
        .unwrap();
    JsonSchemaConfigDumpPass::new(schema.as_str(), config_trees)
        .process(&mut container)
        .unwrap();

    assert!(
        std::fs::read_to_string(reference)
            .unwrap()
            .contains("counting?: CountingConfig,")
    );
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(schema).unwrap()).unwrap();
    assert!(schema["properties"].get("counting").is_some());
    assert_eq!(1, counts.builds.load(Ordering::SeqCst));
}

#[test]
fn testTreesAreReleasedOnceBothDumpPassesRan() {
    let dir = TempDir::new("released");
    let counts = Arc::new(Counts::default());
    let mut container = container(&counts);
    container.set_parameter("kernel.debug", true).unwrap();
    container
        .set_parameter(".kernel.config_dir", dir.path().as_str())
        .unwrap();
    container
        .set_parameter(".kernel.bundles_definition", PhpArray::new())
        .unwrap();
    ServicesBundle::bundle().build(&mut container).unwrap();

    let passes = container
        .get_compiler_pass_config()
        .get_before_optimization_passes();
    let i = passes
        .iter()
        .position(|pass| pass.class() == format!("{PASSES}PhpConfigReferenceDumpPass"))
        .unwrap();
    let [php_pass, json_pass, release_pass] = &passes[i..i + 3] else {
        unreachable!()
    };
    assert_eq!(
        format!("{PASSES}JsonSchemaConfigDumpPass"),
        json_pass.class()
    );
    assert_eq!(
        format!("{PASSES}ExtensionConfigTrees"),
        release_pass.class()
    );

    php_pass.process(&mut container).unwrap();
    json_pass.process(&mut container).unwrap();
    assert!(counts.has_tree());

    release_pass.process(&mut container).unwrap();
    assert!(!counts.has_tree());
}
