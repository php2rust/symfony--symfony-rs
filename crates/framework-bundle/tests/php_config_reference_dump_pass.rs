//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\PhpConfigReferenceDumpPassTest.php.
//! The bundles are the container builder's bundle classes (the kernel's,
//! for `new $bundle()`); the extensions and configurations are Rust
//! types. `assertFileMatchesFormatFile()` is PHPUnit's format matching
//! (`%s`, `%A`, `%w`, ...) as a PCRE pattern. `AppConfiguration` has a
//! boolean root (`new TreeBuilder('app', 'boolean')`): it builds its tree
//! in `build_config_tree()`, as a Rust `TreeBuilder` names its root class.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/PhpConfigReferenceDumpPassTest.php

use std::path::{Path, PathBuf};
use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_config::definition::ConfigurationInterface;
use symfony_config::definition::base_node::Node;
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::definition::builder::node_definition::class;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::{BundleClasses, BundleInterface};
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_framework_bundle::dependency_injection::compiler::PhpConfigReferenceDumpPass;

const NS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\Compiler\\";

fn c(short: &str) -> String {
    format!("{NS}{short}")
}

/// `setUp()` / `tearDown()`: a temporary directory with a read-only
/// subdirectory.
struct Dirs {
    temp_dir: PathBuf,
    read_only_dir: PathBuf,
}

impl Dirs {
    fn new(name: &str) -> Self {
        let temp_dir = std::env::temp_dir().join(format!(
            "sf_test_config_reference_{name}_{}",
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

struct TestConfiguration {
    from_bundle: bool,
}

impl ConfigurationInterface for TestConfiguration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("test")?;
        tree_builder
            .get_root_node()
            .children()
            .scalar_node("enabled")?
            .default_false()?
            .end()
            .array_node("options", None)?
            .children()
            .scalar_node("name")?
            .end()
            .integer_node("count")?
            .end()
            .end()
            .end()
            .boolean_node("fromBundle")?
            .default_value(Value::Bool(self.from_bundle))?
            .end()
            .end();
        Ok(tree_builder)
    }
}

struct AppConfiguration;

impl ConfigurationInterface for AppConfiguration {
    /// `new TreeBuilder('app', 'boolean')` as a tree builder of an array
    /// root: the `TypeError` of its root's class.
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        TreeBuilder::with_type("app", "boolean", None)
    }

    fn build_config_tree(&self) -> std::result::Result<Node, symfony_config::Error> {
        TreeBuilder::<class::Boolean>::with_type("app", "boolean", None)?.build_tree()
    }
}

struct EmptyConfiguration;

impl ConfigurationInterface for EmptyConfiguration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        TreeBuilder::new("empty_config")
    }
}

struct PrototypedConfiguration;

impl ConfigurationInterface for PrototypedConfiguration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("prototyped_config")?;
        tree_builder
            .get_root_node()
            .use_attribute_as_key("name", true)
            .array_prototype()?
            .children()
            .scalar_node("value")?
            .end()
            .end()
            .end();
        Ok(tree_builder)
    }
}

/// An `Extension` with a configuration: `TestExtension`,
/// `EmptyConfigExtension` and `PrototypedConfigExtension`.
struct TestExtension {
    class: String,
    alias: &'static str,
    configuration: fn(bool) -> Box<dyn ConfigurationInterface>,
    from_bundle: bool,
}

impl TestExtension {
    fn test(from_bundle: bool) -> Arc<dyn ExtensionInterface> {
        Arc::new(Self {
            class: c("TestExtension"),
            alias: "test",
            configuration: |from_bundle| Box::new(TestConfiguration { from_bundle }),
            from_bundle,
        })
    }

    fn app() -> Arc<dyn ExtensionInterface> {
        Arc::new(Self {
            class: c("AppExtension"),
            alias: "app",
            configuration: |_| Box::new(AppConfiguration),
            from_bundle: false,
        })
    }

    fn empty_config() -> Arc<dyn ExtensionInterface> {
        Arc::new(Self {
            class: c("EmptyConfigExtension"),
            alias: "empty_config",
            configuration: |_| Box::new(EmptyConfiguration),
            from_bundle: false,
        })
    }

    fn prototyped_config() -> Arc<dyn ExtensionInterface> {
        Arc::new(Self {
            class: c("PrototypedConfigExtension"),
            alias: "prototyped_config",
            configuration: |_| Box::new(PrototypedConfiguration),
            from_bundle: false,
        })
    }
}

impl ExtensionInterface for TestExtension {
    fn class(&self) -> &str {
        &self.class
    }

    fn load(&self, _configs: &[PhpArray], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        self.alias.to_owned()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_configuration(
        &self,
        _config: &[PhpArray],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some((self.configuration)(self.from_bundle))
    }
}

/// `TestBundle` and `EmptyConfigBundle`.
struct TestBundle {
    class: String,
    extension: fn() -> Arc<dyn ExtensionInterface>,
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
        Ok(Some((self.extension)()))
    }

    fn get_name(&self) -> String {
        self.class
            .rsplit('\\')
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    fn get_path(&self) -> String {
        String::new()
    }

    fn set_container(&self, _container: Option<Arc<dyn ContainerInterface>>) {}
}

/// The test's autoloader: symfony/expression-language is installed.
fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(
        "Symfony\\Component\\ExpressionLanguage\\Expression",
    ));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container.set_bundle_classes(
        BundleClasses::new()
            .with(&c("TestBundle"), vec![], || {
                Arc::new(TestBundle {
                    class: c("TestBundle"),
                    extension: || TestExtension::test(true),
                })
            })
            .with(&c("EmptyConfigBundle"), vec![], || {
                Arc::new(TestBundle {
                    class: c("EmptyConfigBundle"),
                    extension: TestExtension::empty_config,
                })
            }),
    );
    container
}

fn known_envs(container: &mut ContainerBuilder, envs: &[&str]) {
    container
        .set_parameter(
            ".container.known_envs",
            Value::Array(PhpArray::list(envs.iter().map(|e| Value::from(*e)))),
        )
        .unwrap();
}

/// `[new FileResource(realpath($dir).'/reference.php')]`, as strings.
fn resources(container: &ContainerBuilder) -> Vec<String> {
    container
        .get_resources()
        .iter()
        .map(|r| String::from_utf8_lossy(&r.to_string()).into_owned())
        .collect()
}

fn realpath(path: &Path) -> String {
    let path = std::fs::canonicalize(path).unwrap();
    let path = path.to_string_lossy();
    // PHP's realpath() on Windows: no `\\?\` prefix
    path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
}

#[test]
fn testProcessWithConfigDir() {
    let dirs = Dirs::new("config_dir");
    let mut container = container();
    known_envs(&mut container, &["test", "dev"]);

    let mut pass = PhpConfigReferenceDumpPass::new(
        Dirs::path(&dirs.temp_dir, "reference.php"),
        php_array![c("TestBundle") => php_array!["all" => true]],
    );
    pass.process(&mut container).unwrap();

    let reference_file = dirs.temp_dir.join("reference.php");
    assert!(reference_file.is_file());

    let content = std::fs::read_to_string(&reference_file).unwrap();
    assert!(
        content
            .contains("namespace Symfony\\Component\\DependencyInjection\\Loader\\Configurator;")
    );
    assert!(content.contains("final class App"));
    assert!(content.contains("public static function config(array $config): array"));
    let expected = format!(
        "{}{}reference.php",
        realpath(&dirs.temp_dir),
        std::path::MAIN_SEPARATOR
    );
    assert_eq!(
        vec![expected.replace('\\', "/")],
        resources(&container)
            .iter()
            .map(|r| r.replace('\\', "/"))
            .collect::<Vec<_>>()
    );
}

#[test]
fn testProcessIgnoresFileWriteErrors() {
    let dirs = Dirs::new("write_errors");
    let mut container = container();
    known_envs(&mut container, &["dev", "prod", "test"]);

    let mut pass = PhpConfigReferenceDumpPass::new(
        Dirs::path(&dirs.read_only_dir, "reference.php"),
        php_array![c("TestBundle") => php_array!["all" => true]],
    );

    pass.process(&mut container).unwrap();
    assert!(!dirs.read_only_dir.join("reference.php").exists());
    assert_eq!(Vec::<String>::new(), resources(&container));
}

#[test]
fn testProcessWithInvalidBundleClass() {
    // #[TestWith([self::class])], #[TestWith(['Symfony\\NotARealClass'])]
    for invalid_class in [
        c("PhpConfigReferenceDumpPassTest"),
        "Symfony\\NotARealClass".to_owned(),
    ] {
        let dirs = Dirs::new("invalid_bundle");
        let mut container = container();
        known_envs(&mut container, &["test", "dev"]);

        let mut pass = PhpConfigReferenceDumpPass::new(
            Dirs::path(&dirs.temp_dir, "reference.php"),
            php_array![invalid_class.as_str() => php_array!["dev" => true]],
        );
        pass.process(&mut container).unwrap();

        assert!(dirs.temp_dir.join("reference.php").is_file());
    }
}

/// PHPUnit's `StringMatchesFormatDescription`: the format as an anchored
/// PCRE pattern.
fn format_pattern(format: &str) -> Vec<u8> {
    let mut pattern = b"/^".to_vec();
    let mut chars = format.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '%'
            && let Some(&next) = chars.peek()
        {
            let replacement: Option<&str> = match next {
                '%' => Some("%"),
                'e' => Some(r"\/"),
                's' => Some(r"[^\r\n]+"),
                'S' => Some(r"[^\r\n]*"),
                'a' => Some(r".+?"),
                'A' => Some(r".*?"),
                'w' => Some(r"\s*"),
                'i' => Some(r"[+-]?\d+"),
                'd' => Some(r"\d+"),
                'x' => Some(r"[0-9a-fA-F]+"),
                'f' => Some(r"[+-]?(?:\d+|(?=\.\d))(?:\.\d+)?(?:[Ee][+-]?\d+)?"),
                'c' => Some("."),
                _ => None,
            };
            if let Some(replacement) = replacement {
                chars.next();
                pattern.extend_from_slice(replacement.as_bytes());
                continue;
            }
        }
        // preg_quote($string, '/')
        if ".\\+*?[^]$(){}=!<>|:-#/".contains(ch) {
            pattern.push(b'\\');
        }
        let mut buf = [0; 4];
        pattern.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
    }
    pattern.extend_from_slice(b"$/s");
    pattern
}

fn assert_matches_format(format: &str, actual: &str) {
    let pattern = php_pcre::Pcre::new(&format_pattern(format)).unwrap();
    assert!(
        pattern.is_match(actual.as_bytes()).unwrap(),
        "does not match the format:\n{actual}"
    );
}

#[test]
fn testProcessGeneratesExpectedReferenceFile() {
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/symfony/framework-bundle/Tests/Fixtures/reference.php"
    );
    let Ok(fixture) = std::fs::read_to_string(fixture) else {
        eprintln!("upstream/ not fetched: skipping the reference.php fixture");
        return;
    };

    // symfony/config 8.1.15 writes `array<` for a prototyped list, as
    // symfony/framework-bundle 8.1.15 expects; drop this when that package
    // moves to 8.1.15.
    let fixture = fixture.replace(
        "PrototypedConfigConfig = array<string, array{",
        "PrototypedConfigConfig = array<%Sarray{",
    );

    let dirs = Dirs::new("fixture");
    let mut container = container();
    known_envs(&mut container, &["dev", "prod", "test"]);

    container.register_extension(TestExtension::test(false));
    container.register_extension(TestExtension::app());
    container.register_extension(TestExtension::empty_config());
    container.register_extension(TestExtension::prototyped_config());

    let mut pass = PhpConfigReferenceDumpPass::new(
        Dirs::path(&dirs.temp_dir, "reference.php"),
        php_array![
            c("TestBundle") => php_array!["all" => true],
            c("EmptyConfigBundle") => php_array!["all" => true],
        ],
    );
    pass.process(&mut container).unwrap();

    let actual = std::fs::read_to_string(dirs.temp_dir.join("reference.php")).unwrap();
    assert_matches_format(&fixture, &actual);
    let expected = format!(
        "{}{}reference.php",
        realpath(&dirs.temp_dir),
        std::path::MAIN_SEPARATOR
    );
    assert_eq!(
        vec![expected.replace('\\', "/")],
        resources(&container)
            .iter()
            .map(|r| r.replace('\\', "/"))
            .collect::<Vec<_>>()
    );
}
