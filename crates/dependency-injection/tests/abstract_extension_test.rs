//! Tests/Extension/AbstractExtensionTest.php. Names and assertions are
//! PHPUnit's. Each anonymous `AbstractExtension` subclass is a
//! [`TestSubject`] whose class file is the test's own
//! (`Tests/Extension/AbstractExtensionTest.php`), so its imports of
//! `../Fixtures/config/...` find upstream's fixtures. The PHP files they
//! import (`definition/foo.php`, `definition/multiple/*.php`,
//! `services.php`) are Rust ports registered under their paths; the YAML
//! files are loaded as they are.
//!
//! Upstream: symfony/dependency-injection Tests/Extension/AbstractExtensionTest.php Tests/Fixtures/config/definition/foo.php Tests/Fixtures/config/definition/multiple/bar.php
//! Upstream: symfony/dependency-injection Tests/Fixtures/config/definition/multiple/baz.php Tests/Fixtures/config/services.php
#![allow(non_snake_case, clippy::unwrap_used)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::container_builder::ContainerBuilder;
use php2rs_rustfony_dependency_injection::exception::Result;
use php2rs_rustfony_dependency_injection::extension::{
    AbstractExtension, ConfigurableExtensionInterface, ExtensionInterface,
    PrependExtensionInterface,
};
use php2rs_rustfony_dependency_injection::loader::configurator::ContainerConfigurator;
use php2rs_rustfony_dependency_injection::loader::{
    ConfigCallable, IgnoreErrors, PhpFile, SharedContainer,
};
use php2rs_rustfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::{ArrayNodeDefinition, TreeBuilder};
use symfony_config::definition::configurator::definition_configurator::CLASS as CONFIGURATOR;
use symfony_config::definition::loader::{DefinitionCallable, DefinitionFile};
use symfony_config::definition::{
    ConfigurableInterface, Configuration, ConfigurationInterface, DefinitionConfigurator, Processor,
};

use crate::loader_support;

type Configure =
    Box<dyn Fn(&DefinitionConfigurator) -> std::result::Result<(), ConfigError> + Send + Sync>;
type Prepend = Box<dyn Fn(&ContainerConfigurator, &SharedContainer) -> Result<()> + Send + Sync>;
type Load =
    Box<dyn Fn(&PhpArray, &ContainerConfigurator, &SharedContainer) -> Result<()> + Send + Sync>;

/// An `AbstractExtension` subclass: the methods it overrides (the others
/// do nothing, as `AbstractExtension`'s), its class file, and the Rust
/// ports of the files under `tests` (upstream's Tests directory).
pub struct TestSubject {
    file: String,
    tests: String,
    configure: Configure,
    prepend: Prepend,
    load: Load,
}

impl TestSubject {
    /// A subclass declared in `tests/<file>`.
    pub fn new(tests: &str, file: &str) -> Self {
        Self {
            file: format!("{tests}/{file}"),
            tests: tests.to_owned(),
            configure: Box::new(|_| Ok(())),
            prepend: Box::new(|_, _| Ok(())),
            load: Box::new(|_, _, _| Ok(())),
        }
    }

    #[must_use]
    pub fn configure(
        mut self,
        f: impl Fn(&DefinitionConfigurator) -> std::result::Result<(), ConfigError>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.configure = Box::new(f);
        self
    }

    #[must_use]
    pub fn prepend(
        mut self,
        f: impl Fn(&ContainerConfigurator, &SharedContainer) -> Result<()> + Send + Sync + 'static,
    ) -> Self {
        self.prepend = Box::new(f);
        self
    }

    #[must_use]
    pub fn load(
        mut self,
        f: impl Fn(&PhpArray, &ContainerConfigurator, &SharedContainer) -> Result<()>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.load = Box::new(f);
        self
    }

    /// The paths a file of the fixtures is located at: from the class
    /// file's directory (`Extension/../Fixtures/...`) and as globbed.
    fn paths(&self, fixture: &str) -> [String; 2] {
        [
            format!("{}/Extension/../Fixtures/config/{fixture}", self.tests),
            format!("{}/Fixtures/config/{fixture}", self.tests),
        ]
    }
}

impl ConfigurableInterface for TestSubject {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        (self.configure)(definition)
    }

    fn file_name(&self) -> Vec<u8> {
        self.file.clone().into_bytes()
    }

    fn definition_files(&self) -> Vec<(Vec<u8>, DefinitionFile)> {
        let mut files = Vec::new();
        for (fixture, name, default) in [
            ("definition/foo.php", "foo", "one"),
            ("definition/multiple/bar.php", "bar", "multi"),
            ("definition/multiple/baz.php", "baz", "multi"),
        ] {
            for path in self.paths(fixture) {
                files.push((path.into_bytes(), definition_file(name, default)));
            }
        }
        files
    }
}

impl ConfigurableExtensionInterface for TestSubject {
    fn prepend_extension(
        &self,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        (self.prepend)(configurator, container)
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        (self.load)(config, configurator, container)
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        self.paths("services.php")
            .into_iter()
            .map(|path| (path, services_php()))
            .collect()
    }
}

/// `definition/foo.php` and `definition/multiple/*.php`: a scalar node
/// `name` with a default value.
fn definition_file(name: &'static str, default: &'static str) -> DefinitionFile {
    DefinitionFile::callable(DefinitionCallable::new(
        &[(Some(CONFIGURATOR), "definition")],
        move |arguments| {
            let definition = arguments[0].as_configurator().unwrap();
            scalar(&definition.root_node(), name, Some(default))
        },
    ))
}

/// `->children()->scalarNode($name)[->defaultValue($default)]->end()->end()`.
pub fn scalar(
    root: &ArrayNodeDefinition<TreeBuilder>,
    name: &str,
    default: Option<&str>,
) -> std::result::Result<(), ConfigError> {
    let node = root.children().scalar_node(name)?;
    let node = match default {
        Some(default) => node.default_value(Value::from(default))?,
        None => node,
    };
    node.end().end();
    Ok(())
}

/// `services.php`.
fn services_php() -> PhpFile {
    PhpFile::callable(ConfigCallable::new(|arguments| {
        arguments
            .configurator
            .services()?
            .set(Some("bar_service"), Some("stdClass"))?;
        Ok(())
    }))
}

/// `import($resource)` of a `ContainerConfigurator`.
pub fn import(configurator: &ContainerConfigurator, resource: &str) -> Result<()> {
    configurator.import(resource, None, IgnoreErrors::Bool(false), &Value::Null)
}

fn tests_dir() -> Option<String> {
    loader_support::fixtures().map(|fixtures| {
        fixtures
            .strip_suffix("/Fixtures")
            .unwrap_or(&fixtures)
            .to_owned()
    })
}

fn subject(tests: &str) -> TestSubject {
    TestSubject::new(tests, "Extension/AbstractExtensionTest.php")
}

#[test]
fn testConfiguration() {
    let Some(tests) = tests_dir() else { return };
    let extension = subject(&tests).configure(|definition| {
        // load one
        definition.import("../Fixtures/config/definition/foo.php", None, false)?;

        // load multiples
        definition.import("../Fixtures/config/definition/multiple/*.php", None, false)?;

        // inline
        scalar(&definition.root_node(), "ping", Some("inline"))
    });

    let expected = php_array![
        "foo" => "one",
        "bar" => "multi",
        "baz" => "multi",
        "ping" => "inline",
    ];

    assert_eq!(expected, process_configuration(extension));
}

#[test]
fn testPrependExtensionConfig() {
    let Some(tests) = tests_dir() else { return };
    let extension = AbstractExtension::new(
        "class@anonymous",
        subject(&tests)
            .configure(|definition| scalar(&definition.root_node(), "foo", None))
            .prepend(|container, _builder| {
                // prepend config from plain array
                container.extension("third", php_array!["foo" => "pong"], true)?;

                // prepend config from external file
                import(container, "../Fixtures/config/packages/ping.yaml")
            })
            .load(|config, container, _builder| {
                container
                    .parameters()
                    .set("foo_param", config.get(&Key::from("foo")).cloned().unwrap())?;
                Ok(())
            }),
    )
    .with_alias("third");

    let mut container = process_prepend_extension(&tests, &extension);

    let expected: Vec<Value> = ["a", "c1", "c2", "b", "ping", "zaa", "pong", "bar"]
        .into_iter()
        .map(|foo| php_array!["foo" => foo].into())
        .collect();

    assert_eq!(expected, container.get_extension_config("third"));

    let container = process_load_extension(&extension, &expected);

    assert_eq!(
        Value::from("bar"),
        container.get_parameter("foo_param").unwrap()
    );
}

#[test]
fn testLoadExtension() {
    let Some(tests) = tests_dir() else { return };
    let extension = AbstractExtension::new(
        "class@anonymous",
        subject(&tests)
            .configure(|definition| {
                definition.import("../Fixtures/config/definition/foo.php", None, false)
            })
            .load(|config, container, _builder| {
                container
                    .parameters()
                    .set("foo_param", Value::Array(config.clone()))?;

                container
                    .services()?
                    .set(Some("foo_service"), Some("stdClass"))?;

                import(container, "../Fixtures/config/services.php")
            }),
    )
    .with_alias("micro");

    let container = process_load_extension(&extension, &[php_array!["foo" => "bar"].into()]);

    assert_eq!(
        Value::Array(php_array!["foo" => "bar"]),
        container.get_parameter("foo_param").unwrap()
    );
    assert!(container.has_definition("foo_service"));
    assert!(container.has_definition("bar_service"));
}

fn process_configuration(configurable: TestSubject) -> PhpArray {
    let configuration = Configuration::new(Arc::new(configurable), None, "micro");

    let tree = configuration
        .get_config_tree_builder()
        .unwrap()
        .build_tree()
        .unwrap();
    Processor::new().process(&tree, &PhpArray::new()).unwrap()
}

fn process_prepend_extension(
    tests: &str,
    extension: &dyn PrependExtensionInterface,
) -> ContainerBuilder {
    let third_extension = AbstractExtension::new(
        "class@anonymous",
        subject(tests).configure(|definition| {
            definition.import("../Fixtures/config/definition/foo.php", None, false)
        }),
    )
    .with_alias("third");

    let mut container = create_container_builder();
    container.register_extension(Arc::new(third_extension));
    container
        .load_from_extension("third", Some(php_array!["foo" => "bar"]))
        .unwrap();

    extension.prepend(&mut container).unwrap();

    container
}

fn process_load_extension(
    extension: &dyn ExtensionInterface,
    configs: &[Value],
) -> ContainerBuilder {
    let mut container = create_container_builder();

    extension.load(configs, &mut container).unwrap();

    container
}

fn create_container_builder() -> ContainerBuilder {
    ContainerBuilder::with_parameter_bag(
        ParameterBag::new(&php_array!["kernel.environment" => "test"]).unwrap(),
    )
}

/// `getConfiguration()` gives a `Configuration` of the subclass.
#[test]
fn get_configuration_is_a_configuration() {
    let Some(tests) = tests_dir() else { return };
    let extension = AbstractExtension::new("class@anonymous", subject(&tests)).with_alias("micro");
    let container = create_container_builder();
    let configuration = extension.get_configuration(&[], &container).unwrap();
    let tree = configuration
        .get_config_tree_builder()
        .unwrap()
        .build_tree()
        .unwrap();
    assert_eq!(b"micro".as_slice(), tree.get_name().as_bytes());
}
