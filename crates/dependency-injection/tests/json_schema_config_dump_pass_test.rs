//! `FrameworkBundle`'s
//! Tests/DependencyInjection/Compiler/JsonSchemaConfigDumpPassTest.php at
//! v8.2.2: the tests of the pass with bundles of their own. The tests of
//! the schemas of `FrameworkBundle`, `SecurityBundle` and the component
//! bundles belong to those crates. Names and assertions are PHPUnit's; the
//! bundles come from [`BundleClasses`] in place of PHP's class loader.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/JsonSchemaConfigDumpPassTest.php

use std::path::{Path, PathBuf};
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, json, php_array};
use php2rs_rustfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use php2rs_rustfony_dependency_injection::compiler::{
    CompilerPassInterface, ExtensionConfigTrees, JsonSchemaConfigDumpPass,
};
use php2rs_rustfony_dependency_injection::container_interface::ContainerInterface;
use php2rs_rustfony_dependency_injection::extension::ExtensionInterface;
use php2rs_rustfony_dependency_injection::kernel::{BundleClasses, BundleInterface};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Result};
use symfony_config::definition::ConfigurationInterface;
use symfony_config::definition::builder::TreeBuilder;
use symfony_yaml::Flags;
use symfony_yaml::schema::{SchemaValidator, SchemaValidatorInterface};

const NS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\Compiler\\";

type TreeResult = std::result::Result<TreeBuilder, symfony_config::Error>;

/// `setUp()` / `tearDown()`: a temporary directory with a read-only
/// subdirectory.
struct Dirs {
    temp_dir: PathBuf,
    read_only_dir: PathBuf,
}

impl Dirs {
    fn new(name: &str) -> Self {
        let temp_dir = std::env::temp_dir().join(format!(
            "sf_dependency-injection_json_schema_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();
        // Create a read-only directory to simulate write errors
        let read_only_dir = temp_dir.join("readonly");
        std::fs::create_dir_all(&read_only_dir).unwrap();
        let mut permissions = std::fs::metadata(&read_only_dir).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&read_only_dir, permissions).unwrap();
        Self {
            temp_dir,
            read_only_dir,
        }
    }

    /// The path as PHP sees it: `/` separators.
    fn path(dir: &Path, file: &str) -> String {
        format!("{}/{file}", dir.to_string_lossy().replace('\\', "/"))
    }
}

impl Drop for Dirs {
    fn drop(&mut self) {
        if let Ok(metadata) = std::fs::metadata(&self.read_only_dir) {
            let mut permissions = metadata.permissions();
            #[expect(
                clippy::permissions_set_readonly_false,
                reason = "the test's own directory, made writable again to remove it"
            )]
            permissions.set_readonly(false);
            let _ = std::fs::set_permissions(&self.read_only_dir, permissions);
        }
        let _ = std::fs::remove_dir_all(&self.temp_dir);
    }
}

/// `JsonSchemaTestBundle`, `JsonSchemaDevBundle` and
/// `JsonSchemaShortcutBundle`, with their extensions and configurations.
#[derive(Clone, Copy)]
enum Fixture {
    Test,
    Dev,
    Shortcut,
}

impl Fixture {
    const ALL: [Self; 3] = [Self::Test, Self::Dev, Self::Shortcut];

    fn bundle_class(self) -> String {
        format!("{NS}{}Bundle", self.prefix())
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::Test => "JsonSchemaTest",
            Self::Dev => "JsonSchemaDev",
            Self::Shortcut => "JsonSchemaShortcut",
        }
    }

    fn alias(self) -> &'static str {
        match self {
            Self::Test => "json_schema_test",
            Self::Dev => "json_schema_dev",
            Self::Shortcut => "json_schema_shortcut",
        }
    }
}

impl ConfigurationInterface for Fixture {
    fn get_config_tree_builder(&self) -> TreeResult {
        let tree_builder = TreeBuilder::new(self.alias())?;
        let children = tree_builder.get_root_node().children();
        match self {
            Self::Test => {
                children
                    .scalar_node("name")?
                    .end()
                    .boolean_node("enabled")?
                    .default_false()?
                    .end()
                    .variable_node("dev")?
                    .alias_of("json_schema_dev")
                    .end()
                    .end();
            }
            Self::Dev => {
                children
                    .boolean_node("toolbar")?
                    .default_true()?
                    .end()
                    .end();
            }
            Self::Shortcut => {
                let children = children.scalar_node("name")?.is_required()?.end();
                let dbal = children.array_node("dbal", None)?;
                dbal.before_normalization()
                    .if_true_with(|v| {
                        matches!(v, Value::Array(v) if v.get(&Key::from("connections")).is_none())
                    })
                    .then(|v| {
                        let connections = php_array!["default" => v];
                        Ok(Value::Array(php_array!["connections" => connections]))
                    })
                    .end()?
                    .children()
                    .array_node("connections", None)?
                    .use_attribute_as_key("name", true)
                    .array_prototype()?
                    .children()
                    .scalar_node("url")?
                    .end()
                    .end();
            }
        }
        Ok(tree_builder)
    }
}

/// The extension of a fixture bundle.
struct TestExtension {
    fixture: Fixture,
    class: String,
}

impl ExtensionInterface for TestExtension {
    fn class(&self) -> &str {
        &self.class
    }

    fn load(&self, _configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        self.fixture.alias().to_owned()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(self.fixture))
    }
}

struct TestBundle {
    fixture: Fixture,
    class: String,
}

impl BundleInterface for TestBundle {
    fn class(&self) -> &str {
        &self.class
    }

    fn boot(&self) -> Result<()> {
        Ok(())
    }

    fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    fn build(&self, _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_container_extension(&self) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(TestExtension {
            fixture: self.fixture,
            class: format!("{NS}{}Extension", self.fixture.prefix()),
        })))
    }

    fn get_name(&self) -> String {
        format!("{}Bundle", self.fixture.prefix())
    }

    fn get_path(&self) -> String {
        String::new()
    }

    fn set_container(&self, _container: Option<Arc<dyn ContainerInterface>>) {}
}

/// A builder that knows symfony/yaml and the fixture bundles.
fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class("Symfony\\Component\\Yaml\\Yaml"));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container.set_bundle_classes(Fixture::ALL.iter().fold(
        BundleClasses::new(),
        |classes, &fixture| {
            let class = fixture.bundle_class();
            classes.with(&class.clone(), vec![], move || {
                Arc::new(TestBundle {
                    fixture,
                    class: class.clone(),
                })
            })
        },
    ));
    container
}

/// Runs the pass for `$bundles`, with their environments.
fn process(file: &str, bundles: &[(Fixture, &[&str])]) -> ContainerBuilder {
    let mut definition = PhpArray::new();
    for (fixture, envs) in bundles {
        let envs: PhpArray = envs
            .iter()
            .map(|env| (Key::from(*env), Value::Bool(true)))
            .collect();
        definition.insert(fixture.bundle_class(), Value::Array(envs));
    }
    let mut container = container();
    JsonSchemaConfigDumpPass::new(file, ExtensionConfigTrees::new(definition))
        .process(&mut container)
        .unwrap();
    container
}

/// `json_decode(file_get_contents($file), true)`.
fn schema(file: &str) -> Value {
    json::decode_assoc(&std::fs::read(file).unwrap(), 512, false).unwrap()
}

/// `$value[$path[0]][$path[1]]...`, `None` for a key that is missing.
fn at<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(value, |value, key| match value {
        Value::Array(array) => array.get(&Key::from(*key)),
        _ => None,
    })
}

#[track_caller]
fn assert_reference(expected: &str, schema: &Value, path: &[&str]) {
    let expected = Value::Array(php_array!["$ref" => expected]);
    let actual = at(schema, path);
    assert!(actual.is_some_and(|a| expected.identical(a)), "{actual:?}");
}

#[test]
fn testProcessGeneratesSchemaFile() {
    let dirs = Dirs::new("generates");
    let file = Dirs::path(&dirs.temp_dir, "schema.json");

    let container = process(&file, &[(Fixture::Test, &["all"])]);

    let schema = schema(&file);
    let text = |key: &str| at(&schema, &[key]).cloned();
    assert_eq!(
        Some(Value::from("https://json-schema.org/draft/2020-12/schema")),
        text("$schema")
    );
    assert_eq!(Some(Value::from("object")), text("type"));
    let node = "#/$defs/nodes/json_schema_test";
    assert!(at(&schema, &["$defs", "nodes", "json_schema_test"]).is_some());
    assert_reference(node, &schema, &["properties", "json_schema_test"]);
    assert_reference(
        "#/$defs/types/variable",
        &schema,
        &["$defs", "nodes", "json_schema_test", "properties", "dev"],
    );
    assert!(at(&schema, &["properties", "when@all"]).is_none());
    // patternProperties allows any when@<custom-env> with 'all' bundles
    assert_reference(
        node,
        &schema,
        &[
            "patternProperties",
            "^when@[a-zA-Z0-9]+$",
            "properties",
            "json_schema_test",
        ],
    );
    let resources: Vec<String> = container
        .get_resources()
        .iter()
        .map(|r| String::from_utf8_lossy(&r.to_string()).into_owned())
        .collect();
    let real = php2rs_compatibility_tools::value::path::realpath(file.as_bytes()).unwrap();
    assert_eq!([String::from_utf8_lossy(&real)], resources.as_slice());
}

#[test]
fn testProcessCreatesWhenEnvProperties() {
    let dirs = Dirs::new("when_env");
    let file = Dirs::path(&dirs.temp_dir, "schema_env.json");

    process(&file, &[(Fixture::Test, &["dev", "test"])]);

    let schema = schema(&file);
    assert!(at(&schema, &["properties", "json_schema_test"]).is_none());
    assert_reference(
        "#/$defs/nodes/json_schema_test",
        &schema,
        &["properties", "when@dev", "properties", "json_schema_test"],
    );
    assert!(at(&schema, &["properties", "when@test"]).is_some());
}

#[test]
fn testProcessMixedEnvs() {
    let dirs = Dirs::new("mixed_envs");
    let file = Dirs::path(&dirs.temp_dir, "schema_mixed.json");

    process(
        &file,
        &[(Fixture::Test, &["all"]), (Fixture::Dev, &["dev"])],
    );

    let schema = schema(&file);
    // 'all' bundle in root properties
    assert_reference(
        "#/$defs/nodes/json_schema_test",
        &schema,
        &["properties", "json_schema_test"],
    );
    // the alias node references the schema of the aliased extension
    assert_reference(
        "#/$defs/nodes/json_schema_dev",
        &schema,
        &["$defs", "nodes", "json_schema_test", "properties", "dev"],
    );
    // dev-only bundle not in root properties
    assert!(at(&schema, &["properties", "json_schema_dev"]).is_none());
    // when@dev contains both the 'all' bundle and the dev-only bundle, with additionalProperties: false
    let when_dev = at(&schema, &["properties", "when@dev"]).unwrap();
    assert!(at(when_dev, &["properties", "json_schema_test"]).is_some());
    assert!(at(when_dev, &["properties", "json_schema_dev"]).is_some());
    assert_eq!(
        Some(&Value::Bool(false)),
        at(when_dev, &["additionalProperties"])
    );
    // when@dev must not be nested inside another when@
    assert!(at(when_dev, &["properties", "when@dev"]).is_none());
}

#[test]
fn testProcessWhenEnvNotNested() {
    let dirs = Dirs::new("not_nested");
    let file = Dirs::path(&dirs.temp_dir, "schema_nested.json");

    process(
        &file,
        &[(Fixture::Test, &["all"]), (Fixture::Dev, &["dev", "test"])],
    );

    let schema = schema(&file);
    for (env, other) in [("when@test", "when@dev"), ("when@dev", "when@test")] {
        assert!(at(&schema, &["properties", env, "properties"]).is_some());
        assert!(at(&schema, &["properties", env, "properties", other]).is_none());
    }
}

/// Whether the configuration `$yaml` is valid for the schema.
fn is_valid(file: &str, yaml: &str) -> bool {
    let config = symfony_yaml::parse(yaml.as_bytes(), Flags::NONE).unwrap();
    SchemaValidator::new()
        .validate(&config, &PhpString::from(file), None)
        .unwrap()
        .is_empty()
}

#[test]
fn testGeneratedSchemaAcceptsWhatNormalizationOrAnotherFileCompletes() {
    let dirs = Dirs::new("completed");
    let file = Dirs::path(&dirs.temp_dir, "completed_schema.json");

    process(&file, &[(Fixture::Shortcut, &["all"])]);

    assert!(is_valid(
        &file,
        "
json_schema_shortcut:
    name: app
    dbal:
        url: 'sqlite:///:memory:'

when@test:
    json_schema_shortcut:
        dbal:
            url: 'sqlite:///:memory:'
"
    ));
}

#[test]
fn testGeneratedSchemaAcceptsImportsParametersAndServicesInTheBlockOfAnEnvironment() {
    let dirs = Dirs::new("when");
    let file = Dirs::path(&dirs.temp_dir, "when_schema.json");

    process(
        &file,
        &[(Fixture::Test, &["all"]), (Fixture::Dev, &["dev"])],
    );

    assert!(is_valid(
        &file,
        "
when@dev:
    imports:
        - { resource: services_dev.yaml }

    parameters:
        app.debug: true

    services:
        App\\Debug\\Collector: ~

    json_schema_dev:
        toolbar: true
"
    ));
    assert!(!is_valid(
        &file,
        "
when@dev:
    unknown_extension: ~
"
    ));
}

#[test]
fn testProcessIgnoresFileWriteErrors() {
    let dirs = Dirs::new("write_errors");
    let file = Dirs::path(&dirs.read_only_dir, "schema.json");

    let container = process(&file, &[(Fixture::Test, &["all"])]);

    assert!(!dirs.read_only_dir.join("schema.json").exists());
    assert!(container.get_resources().is_empty());
}
